import { loadChange, saveChange, type ChangeQuestion, type ChangeRecord } from "../backport/change.js";
import type { Workspace } from "../workspace.js";
import { openOf } from "./clarified.js";
import { upholdChange } from "./failure.js";
import { loadFindings } from "../gates/findings.js";
import type { ResultObject } from "./result.js";

/**
 * S2-06 (P-E, OD-18): when sherpa proposes the green light. It holds when no question is open on the flow, Verify passed on its
 * drafts, every deterministic layer of G2 passed (the packet was staged: G2 waited only for a person), every judge's finding was
 * a question a person answered (S2-02), and the high-confidence criterion holds. Until the independent evaluator exists (S4-11)
 * and the criterion is measured (S5-06), the criterion is conservative: the policy, in shadow, has no failing condition other
 * than "not measured", or a person said that what it could not confirm is intended. The policy never approves: it only makes
 * sherpa ask more.
 */
export interface Readiness {
  ready: boolean;
  /** Why not yet, in words, one line per reason. */
  why: string[];
  /** The policy's failing conditions no person answered yet: each becomes a question of the flow. */
  ask: { ir: string; version: string; condition: string; title: string }[];
}

export const EVALUATOR_OPTIONS = ["yes: it is intended (the green light is proposed)", "no: the specification changes (the reviser revises the draft, then Verify)"];

/** The policy's failing conditions on a staged packet, by IR: what is not "holds" and not "(not measured)". */
export function failingConditions(staged: Pick<ResultObject, "policy">): Readiness["ask"] {
  return staged.policy.flatMap((p) =>
    p.failing.filter((f) => !f.endsWith(" (not measured)")).map((f) => {
      const [condition, ...title] = f.split(" ");
      return { ir: p.ir, version: p.version, condition: condition!, title: title.join(" ") };
    }),
  );
}

const keyOf = (a: { ir: string; version: string; condition: string }): string => `${a.ir}@${a.version}:${a.condition}`;

/** Whether the green light is proposed for this staged packet (S2-06). */
export function greenLightReady(root: string, c: ChangeRecord, ws: Workspace, staged: Pick<ResultObject, "policy">, now: Date): Readiness {
  const why: string[] = [];
  const open = openOf(root, c, ws, now);
  if (open.length > 0) why.push(`${open.length} question(s) are open: ${open.join(", ")}`);
  if (c.verify && !c.verify.ok) why.push(`Verify did not pass on the drafts: ${c.verify.blocking.map((b) => b.message).join("; ")}`);
  const asked = new Map(c.questions.filter((q) => q.by === "evaluator" && q.evaluator).map((q) => [keyOf(q.evaluator!), q]));
  const ask: Readiness["ask"] = [];
  for (const f of failingConditions(staged)) {
    const q = asked.get(keyOf(f));
    if (q?.answer !== undefined && /^\s*yes\b/i.test(q.answer)) continue;
    if (q?.answer === undefined && q) why.push(`the evaluator could not confirm ${f.title} on ${f.ir}, and ${q.id} asks whether it is intended`);
    else {
      why.push(`the evaluator could not confirm ${f.title} on ${f.ir}`);
      ask.push(f);
    }
  }
  return { ready: why.length === 0, why, ask };
}

/** Asks a person about each condition the evaluator could not confirm (S2-06); the packet is staged again once they answer. */
export function askEvaluator(root: string, id: string, ask: Readiness["ask"]): ChangeQuestion[] {
  const change = loadChange(root, id);
  const made = ask.map((f) => {
    const q: ChangeQuestion = {
      id: `E-${change.questions.filter((x) => x.by === "evaluator").length + 1}`,
      by: "evaluator",
      question: `The evaluator could not confirm that ${f.title.replace(/^\w/, (x) => x.toLowerCase())} on ${f.ir}. Is it intended?`,
      options: EVALUATOR_OPTIONS,
      default: EVALUATOR_OPTIONS[0]!,
      about: [f.ir],
      evaluator: { ir: f.ir, version: f.version, condition: f.condition },
    };
    change.questions.push(q);
    return q;
  });
  saveChange(root, change);
  return made;
}

/** A person's answer to what the evaluator could not confirm: yes keeps the specification; no sends its draft to the reviser. */
export function answerEvaluator(root: string, change: ChangeRecord, q: ChangeQuestion, answer: string, now: Date): void {
  if (!/^\s*(yes|no)\b/i.test(answer)) throw new Error(`${q.id} is answered "yes" (it is intended) or "no" (the specification changes), then why`);
  // The packet's questions are answered together: a no sends the draft to the reviser once none of them is open.
  const batch = change.questions.filter((x) => x.by === "evaluator" && x.id !== q.id);
  if (batch.some((x) => x.answer === undefined)) return;
  for (const x of [...batch.map((b) => ({ q: b, answer: b.answer! })), { q, answer }]) {
    const id = `g2.evaluator:${change.id}:${x.q.id}`;
    if (!/^\s*no\b/i.test(x.answer) || loadFindings(root, "G2", x.q.evaluator!.ir).some((f) => f.id === id)) continue;
    upholdChange(root, change, x.q.evaluator!.ir, id, "g2.evaluator", x.q.question, x.answer, "the evaluator could not confirm it (S2-06)", now);
  }
}
