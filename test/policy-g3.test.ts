import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { g3Verdict, type G3Inputs } from "../src/core/policy.js";
import { frozenSample } from "./support/code-side.js";
import { approveAs } from "./support/signers.js";

/** Code every condition attests. */
const sound = (): G3Inputs => ({
  ir: "notes.feature",
  version: "0.2.0",
  target: "ios",
  code: "sha256:abc",
  layer1: [],
  openBlocking: [],
  exceptions: [],
  repaired: [],
  outside: [],
  judge: { role: "verifier", state: "over", evidence: "notes-verify-skill-seeded over its floors" },
  g2: "attest",
  exhausted: [],
});
const META = { approval: "G3-notes.feature@ios-1", at: "2026-12-12T10:00:00.000Z" };
const states = (inputs: G3Inputs) => Object.fromEntries(g3Verdict(inputs, META).conditions.map((c) => [c.id, c.holds]));
const ALL = { Q1: "holds", Q2: "holds", Q3: "holds", Q4: "holds", Q5: "holds", Q6: "holds", Q7: "holds", Q8: "holds" };

describe("the policy's verdict at G3, one condition at a time", () => {
  it("attests code every condition holds for, in shadow", () => {
    expect(g3Verdict(sound(), META)).toMatchObject({ verdict: "attest", shadow: true, approval: META.approval, target: "ios" });
    expect(states(sound())).toEqual(ALL);
  });

  const cases: [string, (i: G3Inputs) => void][] = [
    ["Q1: a deterministic check of G3 fails", (i) => i.layer1.push("trace/walk: the walk walk03 has no test")],
    ["Q2: a blocking finding of the verifier is open", (i) => i.openBlocking.push("g3.skill:accessibility:Sources/NotesFeature/NoteListView.swift: no identifier")],
    ["Q3: the IR is high risk", (i) => i.exceptions.push("the IR is high risk: a person reads its code")],
    ["Q4: a unit needed a repair", (i) => (i.repaired = ["notes.feature/useCase/createNote"])],
    ["Q5: a region outside the changed element changed", (i) => i.outside.push("notes.feature/screenModel/NoteList saveTapped")],
    ["Q6: the G3 verifier's group changed since G0 measured it", (i) => (i.judge = { role: "verifier", state: "drifted", evidence: "G0 has not seen the role:verifier in use" })],
    ["Q7: the policy refused the IR at G2", (i) => (i.g2 = "refuse")],
    ["Q8: a run stopped on its budget", (i) => i.exhausted.push("the run r1 stopped on budget")],
  ];
  for (const [title, spoil] of cases) {
    it(`refuses when only ${title}`, () => {
      const inputs = sound();
      spoil(inputs);
      expect(states(inputs)).toEqual({ ...ALL, [title.slice(0, 2)]: "fails" });
      expect(g3Verdict(inputs, META).verdict).toBe("refuse");
    });
  }

  it("neither attests nor refuses when the G3 verifier has no G0 case and no generation is on record, and says both", () => {
    const inputs = sound();
    inputs.judge = { role: "verifier", state: "unmeasured", evidence: "no G0 case measures it" };
    inputs.repaired = null;
    expect(states(inputs)).toEqual({ ...ALL, Q4: "unmeasured", Q6: "unmeasured" });
    expect(g3Verdict(inputs, META).verdict).toBe("unmeasured");
  });
});

describe("the G3 verdict beside the approval", () => {
  it("is written when G3 records its verdict under a green light, decides nothing, and is read back by target", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    expect(api.policyShowG3(session.root, "notes.feature")).toEqual([]);
    const { approval } = await approveAs(session, "G3", "notes.feature@ios");
    expect(approval).toBeDefined();
    const [verdict] = api.policyShowG3(session.root, "notes.feature", "ios");
    // The policy's verdict names the green light the G3 verdict was recorded under (0183).
    expect(verdict).toMatchObject({ ir: "notes.feature", target: "ios", shadow: true, approval: (approval as { greenLight: string }).greenLight });
    expect(verdict!.conditions.map((c) => c.id)).toEqual(["Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q7", "Q8"]);
    const by = Object.fromEntries(verdict!.conditions.map((c) => [c.id, c.holds]));
    // The stand-in wrote every unit on the first try, and nothing is high risk.
    expect(by["Q1"]).toBe("holds");
    expect(by["Q3"]).toBe("holds");
    expect(by["Q4"]).toBe("holds");
    // The gate passes on its programs whatever the policy's verdict says.
    expect((await api.gateRun(session, "G3", "notes.feature@ios")).status).toBe("pass");
    expect(api.policyShowG3(session.root, "notes.feature", "ios")).toHaveLength(1);
    expect(api.policyShowG3(session.root, "notes.feature", "android")).toEqual([]);
  });
});
