import * as api from "../../src/core/api.js";
import { flowAnswer, flowApprove, flowNext, flowStatus, type FlowStatus } from "../../src/core/flow/flow.js";
import { NOW } from "./stand-in.js";
import { OWNER } from "./signers.js";

/** Drives a flow as an IDE would: the next machine step while nobody must act, else the person's act. Gives the phases seen. */
export async function drive(session: api.Session, id: string, person: { answers?: string[]; key?: string; keyless?: boolean; intent?: string; until?: (s: FlowStatus) => boolean } = {}): Promise<{ phases: string[]; acts: string[]; last: FlowStatus }> {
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
      acts.push(`${s.waiting.what}${s.waiting.approve ? ` ${s.waiting.approve}` : ""}`);
      if (s.waiting.what === "answer" && s.waiting.act === "flow.answer") flowAnswer(session.root, id, answers.shift() ?? "default", undefined, NOW());
      else if (s.waiting.what === "intent" && person.intent) api.changeIntent(session.root, id, person.intent, keyed, NOW());
      else if (s.waiting.what === "approve") await flowApprove(session, id, s.waiting.packet!, keyed);
      else return { phases, acts, last: s };
      continue;
    }
    const ran = await flowNext(session, id);
    if (!ran.ran) return { phases, acts, last: ran.status };
  }
  throw new Error(`${id} did not end: ${seen.slice(-8).join(", ")}`);
}

