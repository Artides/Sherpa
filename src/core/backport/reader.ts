import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { lintPacket } from "../packets/lint.js";
import { Words } from "../packets/words.js";
import { prompt } from "../prompts.js";
import { asArray } from "../util.js";
import { Workspace } from "../workspace.js";
import { changeLimits, loadChange, ownRuns, questionsAsked, readDiff, saveChange, type ChangeQuestion, type ReaderQuestion } from "./change.js";
import { exceptional } from "./loop.js";

/**
 * The diff reader (plan 2.4 step 1): in a context of its own it reads the diff, the code it touches and the IR, and answers
 * only questions, at most five, in the words of behavior, each with options and a default. It writes no intent, no scenario
 * and no patch, and its output enters no other context: the record keeps its runs of words so that a program can refuse them.
 */

export const MAX_QUESTIONS = 5;

const OUTPUT = {
  type: "object",
  required: ["questions"],
  additionalProperties: false,
  properties: {
    questions: {
      type: "array",
      description: "At most five, the most important first.",
      items: {
        type: "object",
        required: ["question", "options", "default", "about", "cites"],
        additionalProperties: false,
        properties: {
          question: { type: "string", description: "In the words of what a user does and sees; no code, no identifier." },
          options: { type: "array", items: { type: "string" }, description: "Two to four." },
          default: { type: "string", description: "One of the options." },
          about: { type: "array", items: { type: "string" }, description: "The IDs of the IR elements it bears on." },
          cites: { type: "array", items: { type: "string" }, description: "The lines of the diff it is about, as path:line of the file after the change." },
        },
      },
    },
  },
};

/** What the reader is given: the diff and the touched files (unless the arm is blind), the IR file, and the intent it came with. */
export function readerContext(root: string, changeId: string): { text: string; seen: string[] } {
  const change = loadChange(root, changeId);
  const ws = Workspace.load(root);
  const file = ws.file(change.ir);
  if (!file) throw new Error(`there is no IR ${change.ir}`);
  const pack = ws.packs.get(change.target);
  const base = (pack?.manifest["root"] as string | undefined) ?? `generated/${change.target}`;
  const ir = quoted(file.path, file.source.text);
  const parts = [`The IR the code was generated from, ${file.id} ${file.version}:\n\n${ir}`];
  if (change.given !== undefined) parts.push(`The intent the change came with, in the person's words:\n\n${quoted("intent", change.given)}`);
  if (change.arm === "reader") {
    parts.push(`The diff, on the code of the target ${change.target}:\n\n${quoted("diff", readDiff(root, change.id))}`);
    for (const path of change.files) {
      const full = join(root, base, path);
      if (existsSync(full)) parts.push(quoted(`${base}/${path}`, readFileSync(full, "utf8")));
    }
  }
  return { text: parts.join("\n\n"), seen: [file.source.text, change.given ?? ""] };
}

export interface ReadResult {
  change: string;
  kept: ChangeQuestion[];
  refused: string[];
}

/** Why a question the reader returned is not kept, or nothing when it is: in words, with options and a default among them. */
export function questionProblem(q: ReaderQuestion, ids: Iterable<string>): string | undefined {
  if (q.question.trim() === "") return "it is empty";
  const options = asArray<string>(q.options).filter((o) => o.trim() !== "");
  if (options.length < 2) return "it has fewer than two options";
  if (!options.includes(q.default)) return "its default is not one of its options";
  if (/\bgiven\b[\s\S]*\bwhen\b[\s\S]*\bthen\b/i.test(q.question)) return "it is written as a scenario";
  const lint = lintPacket([q.question, ...options, q.default].join("\n"), ids);
  if (lint.length > 0) return `it is not in words (${lint[0]!.what}: ${lint[0]!.text})`;
  return undefined;
}

/** Runs the reader on a change and records what it asked. Counted: at most three reads per change. */
export async function readChange(runner: ModelRunner, root: string, changeId: string, now: Date): Promise<ReadResult> {
  const change = loadChange(root, changeId);
  const ws = Workspace.load(root);
  if (!["open", "intent"].includes(change.status)) throw new Error(`${change.id} is ${change.status}: the diff is read before the scenarios`);
  if (change.reads.length >= changeLimits(ws).reads) throw new Error(`${change.id} has had ${change.reads.length} reads of its diff, the most a change has (6.2)`);
  const { text, seen } = readerContext(root, changeId);
  const reply = await runner.call<{ questions: ReaderQuestion[] }>({
    role: "diffReader",
    label: `diff.read:${change.id}:${change.reads.length + 1}`,
    ir: change.ir,
    system: [{ text: `${prompt("diff-reader")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: text }],
    output: { schema: OUTPUT },
  });
  const words = new Words(ws, ws.file(change.ir)!);
  const kept: ChangeQuestion[] = [];
  const refused: string[] = [];
  const returned = asArray<ReaderQuestion>(reply.output?.questions);
  for (const [i, q] of returned.entries()) {
    if (i >= MAX_QUESTIONS) {
      refused.push(`${q.question}: more than ${MAX_QUESTIONS} questions`);
      continue;
    }
    const why = questionProblem(q, words.ids);
    if (why) {
      refused.push(`${q.question.slice(0, 120)}: ${why}`);
      continue;
    }
    kept.push({ id: `Q${change.questions.length + kept.length + 1}`, by: "reader", question: q.question, options: q.options.filter((o) => o.trim() !== ""), default: q.default, about: asArray(q.about), cites: asArray(q.cites) });
  }
  // Every run of words the reader wrote is withheld, the refused questions' too: none was meant for another context.
  const texts = returned.flatMap((q) => [q.question, ...asArray<string>(q.options), q.default]);
  change.reads.push({ n: change.reads.length + 1, at: now.toISOString(), kept: kept.length, refused, withheld: ownRuns(texts, seen) });
  change.questions.push(...kept);
  // Past the questions a change takes (2.4 step 7), a person decides on an exception packet.
  const limit = changeLimits(ws).questions;
  const asked = questionsAsked(root, change);
  saveChange(root, asked > limit ? exceptional(ws, change, [`${asked} questions were asked in this change, more than the ${limit} the loop takes (2.4).`]) : change);
  return { change: change.id, kept, refused };
}

/** The reader's questions of a change, as the copy rule and the citations read them. */
export function readerTexts(change: { questions: ChangeQuestion[] }): string[] {
  return change.questions.filter((q) => q.by === "reader").flatMap((q) => [q.question, ...q.options, q.default]);
}

