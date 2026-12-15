import { cpSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { ChangeQuestion, ChangeRecord } from "../src/core/backport/change.js";
import { failingConditions, greenLightReady } from "../src/core/change/ready.js";
import { Workspace } from "../src/core/workspace.js";
import { NOW } from "./support/stand-in.js";

// S2-06: when sherpa proposes the green light, over scripted states (the flow tests are in change.test.ts).

const sample = (): string => {
  const root = mkdtempSync(join(tmpdir(), "sherpa-ready-"));
  cpSync(join(import.meta.dirname, "..", "examples", "notes"), root, { recursive: true });
  return root;
};

/** A flow on a frozen IR of the sample: no draft, so nothing of the IR is open; only what the state below says. */
const flow = (questions: ChangeQuestion[] = [], verify?: ChangeRecord["verify"]): ChangeRecord =>
  ({ id: "CH-9", mode: "spec", ir: "notes.feature", status: "ready", questions, rounds: [], ...(verify ? { verify } : {}) }) as unknown as ChangeRecord;

const policy = (...failing: string[]) => ({ policy: [{ ir: "notes.feature", version: "0.1.0", verdict: failing.length > 0 ? "refuse" : "attest", failing }] });

const P3 = "P3 the scenarios notice enough small changes, and every change to a changed element";
const P7 = "P7 every judge involved is measured by G0 over its floor, on what G0 accepted";
const evaluated = (id: string, condition: string, answer?: string): ChangeQuestion => ({
  id,
  by: "evaluator",
  question: "Is it intended?",
  options: ["yes", "no"],
  default: "yes",
  evaluator: { ir: "notes.feature", version: "0.1.0", condition },
  ...(answer !== undefined ? { answer } : {}),
});

describe("greenLightReady (S2-06)", () => {
  const root = sample();
  const ws = Workspace.load(root);

  it("holds when nothing is open, Verify passed and the policy fails nothing; not measured is no reason to wait", () => {
    expect(greenLightReady(root, flow(), ws, policy(), NOW())).toEqual({ ready: true, why: [], ask: [] });
    expect(greenLightReady(root, flow(), ws, policy("P8 no attempt limit or budget ran out (not measured)"), NOW()).ready).toBe(true);
  });

  it("does not hold while a condition fails that no person answered: each becomes a question, once", () => {
    const r = greenLightReady(root, flow(), ws, policy(P3, P7), NOW());
    expect(r.ready).toBe(false);
    expect(r.ask.map((a) => a.condition)).toEqual(["P3", "P7"]);
    expect(r.why).toEqual([expect.stringMatching(/^the evaluator could not confirm the scenarios notice/), expect.stringMatching(/^the evaluator could not confirm every judge/)]);
    // Asked and not answered: it waits on the question, and asks it no second time.
    const asked = greenLightReady(root, flow([evaluated("E-1", "P3"), evaluated("E-2", "P7")]), ws, policy(P3, P7), NOW());
    expect(asked).toMatchObject({ ready: false, ask: [] });
    expect(asked.why).toEqual(["2 question(s) are open: E-1, E-2", expect.stringContaining("E-1 asks whether it is intended"), expect.stringContaining("E-2 asks whether it is intended")]);
  });

  it("holds once a person said each is intended; a no asks again on the next packet", () => {
    expect(greenLightReady(root, flow([evaluated("E-1", "P3", "yes: we know"), evaluated("E-2", "P7", "yes")]), ws, policy(P3, P7), NOW()).ready).toBe(true);
    const no = greenLightReady(root, flow([evaluated("E-1", "P3", "no: add a scenario"), evaluated("E-2", "P7", "yes")]), ws, policy(P3, P7), NOW());
    expect(no).toMatchObject({ ready: false, ask: [{ condition: "P3" }] });
  });

  it("does not hold with an open question of the flow, or when Verify did not pass", () => {
    const open: ChangeQuestion = { id: "Q-3", by: "reader", question: "Why?", options: [], default: "" };
    expect(greenLightReady(root, flow([open]), ws, policy(), NOW())).toMatchObject({ ready: false, why: [expect.stringContaining("Q-3")] });
    const failed = { at: NOW().toISOString(), hash: "sha256:0", ok: false, blocking: [{ check: "g2.trace", message: "a scenario has no trace" }], advisory: [], machineMs: 0 };
    expect(greenLightReady(root, flow([], failed), ws, policy(), NOW())).toMatchObject({ ready: false, why: [expect.stringContaining("a scenario has no trace")] });
  });

  it("reads the failing conditions as the staged packet says them", () => {
    expect(failingConditions(policy(P3, "P7 x (not measured)"))).toEqual([{ ir: "notes.feature", version: "0.1.0", condition: "P3", title: P3.slice(3) }]);
  });
});
