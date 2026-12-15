import { loadChange, saveChange, type ChangeQuestion, type ChangeRecord } from "../backport/change.js";
import { addPersonFinding } from "../gates/findings.js";
import { Workspace } from "../workspace.js";

/**
 * S2-05 (P-A): after the green light only programs run. A failure of one of them (a generation gap, a build, a test, a layer of G3
 * or G4, code people own that no longer fits) changes nothing in the project (S1-02) and returns the flow to iteration with a
 * question: what it was, and what should change. The same holds when the staging of the green light's packet fails, since it
 * runs the same programs. The person answers it like any question of the flow (`flow.answer`).
 */

/** What a person may answer, by its first word: what changes. */
export const FAILURE_OPTIONS = [
  "spec: the specification changes (the reviser revises the draft, then Verify, then a new green light)",
  "hand: the code people own changes (change it, then flow.next stages the green light again)",
  "pack: the pack is wrong (its owners change it, then flow.next stages the green light again)",
];

export type FailureFix = "spec" | "hand" | "pack";

/**
 * Code people own that the specification's new code would rewrite (T2): its owner says keep (the code stays; the specification
 * changes to agree with it), accept (the model's code replaces it, in the next staging) or adapt (the owner changes it, then
 * flow.next stages the green light again).
 */
export const ESCALATION_OPTIONS = [
  "keep: my code stays as it is; the specification changes to agree with it (the reviser revises the draft)",
  "accept: the regenerated code replaces mine (flow.next stages the green light again with it)",
  "adapt: I change my code (then flow.next stages the green light again)",
];

/** Code people own whose checks failed under the new specification, as the staging found it in its copy. */
export interface Escalated {
  target: string;
  path: string;
  kind: "contract" | "outside";
  problems: string[];
}

/**
 * A program's failure while the green light's packet is staged or applied (S2-05): a check, a build, a test, generation, code
 * unlike what was staged. Only these return the flow to iteration with a question; any other error (a crash, a disk that is
 * full) stays what it is, and the flow resumes from its record.
 */
export class ProgramFailed extends Error {}

/** What generation in the staging copy stopped on: code people own that waits for its owner (S2-05, T2). */
export class HandEscalated extends ProgramFailed {
  constructor(readonly escalated: Escalated[]) {
    super(
      escalated
        .map((e) => `the code people own at ${e.path} (${e.target}) ${e.kind === "contract" ? "no longer fits the new code" : "would be changed outside what the specification changed"}${e.problems.length > 0 ? `: ${e.problems.slice(0, 3).join("; ")}` : ""}`)
        .join("; ") + ".",
    );
  }
}

/** The answer a person gave on code people own, by its first word. */
export const handChoiceOf = (answer: string): "keep" | "accept" | "adapt" | undefined => /^\s*(keep|accept|adapt)\b/i.exec(answer)?.[1]?.toLowerCase() as "keep" | "accept" | "adapt" | undefined;

/** The files whose regenerated code a person accepted, by `<target>:<path>`: the staging takes the model's code for them. */
export function acceptedHand(change: ChangeRecord): Set<string> {
  return new Set(change.questions.filter((q) => q.by === "failure" && q.hand && handChoiceOf(q.answer ?? "") === "accept").map((q) => `${q.hand!.target}:${q.hand!.path}`));
}

/** What the engine proposes, from what failed: code people own, a pack's template or rule, else the specification. */
export function proposedFix(cause: string): FailureFix {
  if (/\b(native|hand|people own|person's code|escalat|keep|adopt)\b/i.test(cause)) return "hand";
  if (/\b(pack|template|lowering|no implementer)\b/i.test(cause)) return "pack";
  return "spec";
}

/** The fix a failure's answer names, or undefined when it names none. */
export function fixOf(answer: string): FailureFix | undefined {
  const word = /^\s*(spec|hand|pack|keep|accept|adapt)\b/i.exec(answer)?.[1]?.toLowerCase();
  // On code people own: keep changes the specification; accept and adapt stage the green light again.
  return word === "keep" ? "spec" : word === "accept" || word === "adapt" ? "hand" : (word as FailureFix | undefined);
}

/**
 * Records what failed as a question of the flow, and lets go of the packet it was staged on: another packet is staged once the
 * person has answered. Returns the question.
 */
export function failureQuestion(root: string, id: string, stage: "staging" | "apply", cause: string, now: Date, escalated: Escalated[] = []): ChangeQuestion {
  const change = loadChange(root, id);
  const when = stage === "apply" ? "After the green light" : "While the green light's packet was staged";
  const add = (q: Omit<ChangeQuestion, "id">): ChangeQuestion => {
    const made = { id: `F-${change.questions.filter((x) => x.by === "failure").length + 1}`, ...q } as ChangeQuestion;
    change.questions.push(made);
    return made;
  };
  // One question per file people own (T2); else one for what failed.
  const asked =
    escalated.length > 0
      ? escalated.map((e) =>
          add({
            by: "failure",
            question: `${when}, the code people own at ${e.path} (${e.target}) ${e.kind === "contract" ? "no longer fits the code the specification now asks for" : "would be changed outside what the specification changed"}${e.problems.length > 0 ? `: ${e.problems.slice(0, 3).join("; ")}` : ""}. Nothing changed in the project. Keep your code, accept the regenerated code, or adapt yours?`,
            options: e.kind === "outside" ? ESCALATION_OPTIONS.slice(1) : ESCALATION_OPTIONS,
            default: ESCALATION_OPTIONS[2]!,
            about: [change.ir],
            hand: { target: e.target, path: e.path },
          }),
        )
      : [
          add({
            by: "failure",
            question: `${when}, a program failed and nothing changed in the project: ${cause} What should change?`,
            options: FAILURE_OPTIONS,
            default: FAILURE_OPTIONS.find((o) => o.startsWith(`${proposedFix(cause)}:`))!,
            about: [change.ir],
          }),
        ];
  const q = asked[0]!;
  delete change.asked;
  change.outcome = `${stage === "apply" ? "the green light was not applied" : "the green light's packet was not staged"}, and nothing in the project changed: ${cause}`;
  saveChange(root, change);
  return q;
}

/**
 * What a person's answer to a failure does (S2-05). spec: the failure becomes a finding a person upheld on the flow's draft, which
 * the reviser revises and Verify checks; the flow goes back to its drafts. hand, pack: the flow waits for the person to run
 * `flow.next` once the code or the pack changed. Refused when it names no fix, or spec on a flow with no draft.
 */
export function answerFailure(root: string, change: ChangeRecord, q: ChangeQuestion, answer: string, now: Date): void {
  if (answer.trim() === "default") answer = q.default;
  const fix = fixOf(answer);
  if (!fix || (q.hand && !handChoiceOf(answer)) || (!q.hand && handChoiceOf(answer))) throw new Error(q.hand ? `${q.id} is answered "keep", "accept" or "adapt", then why (${q.options!.join("; ")})` : `${q.id} is answered by what should change: "spec", "hand" or "pack", then why (${FAILURE_OPTIONS.join("; ")})`);
  if (q.hand && !q.options!.some((o) => o.startsWith(`${handChoiceOf(answer)}:`))) throw new Error(`refused: ${handChoiceOf(answer)} is not an option for ${q.hand.path}: ${q.options!.join("; ")}`);
  if (fix !== "spec") return;
  upholdChange(root, change, change.ir, `g2.after:${change.id}:${q.id}`, "g2.after", q.question, answer, "a program failed after the green light (S2-05)", now);
}

/**
 * A change a person asked for on a draft of the flow, as a finding a person upheld (S2-02): the reviser makes it, Verify checks
 * it. Refused when the flow has no draft of that IR. The flow goes back to its drafts.
 */
export function upholdChange(root: string, change: ChangeRecord, ir: string, id: string, check: string, message: string, answer: string, why: string, now: Date): void {
  const draft = Workspace.load(root).file(ir);
  if (!draft || draft.data["status"] === "frozen") throw new Error(`refused: ${change.id} has no draft of ${ir} to revise`);
  addPersonFinding(root, "G2", ir, {
    id,
    check,
    layer: "verifier",
    severity: "advisory",
    element: ir,
    message,
    evidence: { kind: "check", detail: message, verified: true },
    ask: { about: ir, proposed: "change" },
    status: "upheld",
    artifactHash: "",
    rounds: [
      { by: "reviewer", action: "flag", evidence: why, date: now.toISOString() },
      { by: "human", action: "uphold", evidence: answer, date: now.toISOString() },
    ],
  });
  if (change.status === "ready" || change.status === "token" || change.status === "neutral") change.status = "revised";
}
