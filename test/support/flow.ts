import { expect } from "vitest";
import * as api from "../../src/core/api.js";
import { loadVerdicts } from "../../src/core/gates/verdicts.js";
import { loadApprovals } from "../../src/core/gates/approvals.js";
import { flowAnswer, flowConfirm, flowGreenLight, flowNext, flowStatus, type FlowStatus } from "../../src/core/flow/flow.js";
import { NOW } from "./stand-in.js";
import { OWNER } from "./signers.js";

/** Drives a flow as an IDE would: the next machine step while nobody must act, else the person's act. Gives the phases seen. */
export async function drive(session: api.Session, id: string, person: { answers?: string[]; key?: string; keyless?: boolean; intent?: string; until?: (s: FlowStatus) => boolean; judges?: Record<string, { action: "uphold" | "dismiss"; reason: string }>; evaluator?: Record<string, string> } = {}): Promise<{ phases: string[]; acts: string[]; last: FlowStatus }> {
  const answers = [...(person.answers ?? [])];
  // `keyless`: a person of a project that does not sign acts with no key at all (0179).
  const keyed = person.keyless ? {} : { key: person.key ?? OWNER };
  const phases: string[] = [];
  const acts: string[] = [];
  const seen: string[] = [];
  for (let i = 0; i < 200; i++) {
    const s = flowStatus(session.root, id, NOW());
    if (phases.at(-1) !== s.phase) phases.push(s.phase);
    seen.push(`${s.phase}/${s.step}/${s.change.status}`);
    if (s.phase === "done" || person.until?.(s)) return { phases, acts, last: s };
    if (s.waiting && s.waiting.what !== "unblock") {
      const evaluator = (s.waiting.questions ?? []).length > 0 && s.waiting.questions!.every((q) => q.by === "evaluator");
      acts.push(evaluator ? "evaluator" : `${s.waiting.what}${s.waiting.confirm ? ` ${s.waiting.confirm}` : ""}`);
      // What the evaluator could not confirm (S2-06): the person says it is intended, unless the test says otherwise.
      if (evaluator) for (const q of s.waiting.questions!) flowAnswer(session.root, id, person.evaluator?.[q.id] ?? "yes: the test means it", q.id, NOW());
      else if (s.waiting.what === "answer" && s.waiting.act === "flow.answer") flowAnswer(session.root, id, answers.shift() ?? "default", undefined, NOW());
      else if (s.waiting.what === "intent" && person.intent) api.changeIntent(session.root, id, person.intent, keyed, NOW());
      else if (s.waiting.what === "confirm") await flowConfirm(session, id, s.waiting.packet!, keyed);
      else if (s.waiting.what === "green-light") await flowGreenLight(session, id, s.waiting.packet!, keyed);
      // A question of the brief or the reviser (S2-04): the person takes its default.
      else if (s.waiting.act === "question.close") for (const q of s.waiting.questions ?? []) api.questionClose(session.root, s.waiting.subject!, q.id, keyed, NOW());
      // A judge's question (S2-02): the person keeps the IR, with what answers it, unless the test says to change it.
      else if (s.waiting.act === "finding.decide")
        for (const q of s.waiting.questions ?? []) {
          const said = person.judges?.[q.id] ?? { action: "dismiss" as const, reason: "answered by the test: the IR says what it means" };
          api.findingDecide(session.root, q.gate!, q.artifact!, q.id, said.action, said.reason, person.keyless ? undefined : (person.key ?? OWNER), NOW());
        }
      else return { phases, acts, last: s };
      continue;
    }
    const ran = await flowNext(session, id);
    if (!ran.ran) return { phases, acts, last: ran.status };
  }
  throw new Error(`${id} did not end: ${seen.slice(-8).join(", ")}`);
}


/** S2-01's acceptance (0183): a flow that reached done recorded exactly one approval, its green light, and counts one decision. */
export function expectOneApproval(root: string, id: string): void {
  expect(loadApprovals(root).filter((a) => a.artifact === id).map((a) => a.id)).toEqual([`GL-${id}-1`]);
  expect(api.changeCount(root, id).decisions).toBe(1);
  // Every program verdict the flow's code got names its one green light (S2-05).
  expect(loadVerdicts(root).filter((v) => v.change === id).every((v) => v.greenLight === `GL-${id}-1`)).toBe(true);
}
