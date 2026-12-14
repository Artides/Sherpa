import { differences } from "../gates/g4.js";
import { splitWords, Words } from "../packets/words.js";
import type { Obj } from "../util.js";
import type { Divergence, DivergenceGroup } from "./change.js";
import type { StepObservation } from "./code.js";

/**
 * Divergences between the code and the IR, grouped by cause (plan 2.4 step 6): the same screen and state before the step,
 * the same action, the same first field that differs. Each group is one question to a person, in words, with three answers:
 * the code holds (the intent grows), the intent holds (the code has a bug), or only on this platform (a hook or a variance).
 */

export const ANSWERS = {
  code: "The code is right: the intent grows to say so",
  intent: "The intent is right: the code has a bug, which the expert fixes",
  platform: "Only on this platform: a hook or a variance, never the shared specification",
} as const;
export type GroupAnswer = keyof typeof ANSWERS;
/** What a divergence question assumes if nobody answers: never the code's behavior (study question 4). */
export const DEFAULT_ANSWER: GroupAnswer = "intent";

/** The steps where the code observed something other than the IR's record, or nothing at all. */
export function divergencesOf(steps: readonly StepObservation[]): Divergence[] {
  const out: Divergence[] = [];
  for (const s of steps) {
    const fields = s.observed === undefined ? ["(nothing observed)"] : differences(s.expected, s.observed);
    if (fields.length === 0) continue;
    out.push({ scenario: s.scenario, step: s.step, before: s.before, action: s.action, fields, expected: s.expected, observed: s.observed });
  }
  // A scenario that diverged once diverges at every later step for the same reason: its first divergence is the one that says why.
  const first = new Map<string, Divergence>();
  for (const d of out) if (!first.has(d.scenario) || first.get(d.scenario)!.step > d.step) first.set(d.scenario, d);
  return [...first.values()];
}

export const causeOf = (d: Divergence): string => `${d.before.screen}/${d.before.state}|${d.action}|${d.fields[0]}`;

/** One group per cause, in the order the causes first appear. */
export function groupDivergences(divergences: readonly Divergence[], words?: Words): DivergenceGroup[] {
  const groups = new Map<string, Divergence[]>();
  for (const d of divergences) groups.set(causeOf(d), [...(groups.get(causeOf(d)) ?? []), d]);
  return [...groups].map(([cause, list]) => ({ cause, divergences: list, question: questionOf(list[0]!, list.length, words), status: "open" as const }));
}

const name = (words: Words | undefined, id: string): string => (words ? words.name(id) : splitWords(id));

function valueAt(value: unknown, path: string): unknown {
  return path.split(".").reduce<unknown>((v, key) => (v !== null && typeof v === "object" ? (v as Obj)[key] : undefined), value);
}

/** A value as a person reads it: a list of element names, a quoted text, a number, nothing. */
function said(words: Words | undefined, field: string, value: unknown): string {
  if (value === undefined || value === null) return "nothing";
  if (field === "visible" || field === "stack") return Array.isArray(value) && value.length > 0 ? (value as string[]).map((id) => name(words, id)).join(", ") : "nothing";
  if (field === "screen" || field === "state") return name(words, String(value));
  if (field === "calls") return Array.isArray(value) && value.length > 0 ? (value as Obj[]).map((c) => `a call to ${name(words, String(c["operation"]).split(".").at(-1)!)}`).join(", ") : "no call";
  if (typeof value === "string") return `“${value}”`;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  return Array.isArray(value) ? `${value.length} item(s)` : "a value";
}

/** What part of the screen a field is, in words. */
function fieldWords(words: Words | undefined, path: string): string {
  const [head, ...rest] = path.split(".");
  if (head === "(nothing observed)") return "it observes nothing";
  if (head === "visible") return "the elements shown";
  if (head === "screen") return "the screen on top";
  if (head === "state") return "the state of the screen";
  if (head === "stack") return "the screens open";
  if (head === "calls") return "the calls to the ports";
  if ((head === "viewState" || head === "derived") && rest.length > 0) return `the value ${name(words, rest[0]!)}`;
  return "what the screen holds";
}

/** The question of a group, in the plan's form: in this situation the code does X; by the approved intent it should do Y. */
export function questionOf(d: Divergence, count: number, words?: Words): string {
  const field = d.fields[0]!;
  const where = d.before.screen ? `on ${name(words, d.before.screen)}, while it is ${name(words, d.before.state)}` : "at the start";
  const action = d.action === "start" ? "the screen opens" : d.action === "expect" ? "nothing more happens" : `the user does ${name(words, d.action)}`;
  const head = field.split(".")[0]!;
  const key = head === "viewState" || head === "derived" ? field.split(".").slice(0, 2).join(".") : head;
  const code = d.observed === undefined ? "shows nothing the tests could observe" : `gives ${said(words, field.split(".").at(-1)!, valueAt(d.observed, key))} as ${fieldWords(words, field)}`;
  const intent = `give ${said(words, field.split(".").at(-1)!, valueAt(d.expected, key))}`;
  return `When ${action} ${where}, the code ${code}; by the approved intent it should ${intent}${count > 1 ? ` (seen in ${count} runs)` : ""}. Which holds?`;
}
