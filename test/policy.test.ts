import { rmSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { policyVerdict, type PolicyInputs } from "../src/core/policy.js";
import { briefed, dataOf, freeze } from "./support/stand-in.js";
import { approveAs } from "./support/signers.js";

/** A version every condition attests. */
const sound = (): PolicyInputs => ({
  ir: "notes.feature",
  version: "0.2.0",
  kind: "feature",
  layer1: [],
  chain: null,
  scenarios: [
    { id: "createANote", author: "scenarioWriter", shown: true, locked: true },
    { id: "archiveANote", author: "scenarioWriter", shown: true, locked: true },
  ],
  mutation: { score: 0.9, survivorsOnChanged: [] },
  threshold: 0.8,
  uncovered: [],
  newAssumptions: [],
  downgraded: [],
  openBlocking: [],
  exceptions: [],
  newVariances: [],
  judges: [
    { role: "verifier", state: "over", evidence: "notes-verifier-labels over its floors" },
    { role: "implementerProxy", state: "over", evidence: "notes-probe-seeded over its floors" },
    { role: "scenarioWriter", state: "over", evidence: "notes-scenario-blind over its floors" },
  ],
  exhausted: [],
});
const META = { approval: "G2-notes.feature-1", at: "2026-12-12T10:00:00.000Z" };
const states = (inputs: PolicyInputs) => Object.fromEntries(policyVerdict(inputs, META).conditions.map((c) => [c.id, c.holds]));
const ALL = { P1: "holds", P2: "holds", P3: "holds", P4: "holds", P5: "holds", P6: "holds", P7: "holds", P8: "holds" };
const only = (id: string, holds = "fails") => ({ ...ALL, [id]: holds });

describe("the policy's verdict, one condition at a time", () => {
  it("attests a version every condition holds for", () => {
    expect(policyVerdict(sound(), META)).toMatchObject({ verdict: "attest", shadow: true, approval: META.approval });
    expect(states(sound())).toEqual(ALL);
  });

  const cases: [string, (i: PolicyInputs) => void][] = [
    ["P1: a deterministic check fails, or the draft is not the end of its chain", (i) => (i.chain = "the draft is not the end of its recorded chain")],
    ["P2: a scenario was last written by another role", (i) => (i.scenarios![1]!.author = "irReviser")],
    ["P3: the mutation score is under the threshold", (i) => (i.mutation!.score = 0.7)],
    ["P4: an assumption is new in this version", (i) => i.newAssumptions.push("Notes are short.")],
    ["P5: a blocking finding of the probe is open", (i) => i.openBlocking.push("g2.ambiguous:ios:createANote: two readings differ")],
    ["P6: the version is major", (i) => i.exceptions.push("This is a major version: what other files rely on may change.")],
    ["P7: a judge's model is not the one G0 measured", (i) => (i.judges[0] = { role: "verifier", state: "drifted", evidence: "the baseline measured claude-haiku-5-5, the role now runs claude-sonnet-5-5" })],
    ["P8: a run stopped on its budget", (i) => i.exhausted.push("the run r1 stopped on budget: the ir budget has $0.01 left")],
  ];
  for (const [title, spoil] of cases) {
    it(`refuses when only ${title}`, () => {
      const inputs = sound();
      spoil(inputs);
      expect(states(inputs)).toEqual(only(title.slice(0, 2)));
      expect(policyVerdict(inputs, META).verdict).toBe("refuse");
    });
  }

  it("neither attests nor refuses when a judge has no G0 case and the mutation score is missing, and says both", () => {
    const inputs = sound();
    inputs.judges[2] = { role: "scenarioWriter", state: "unmeasured", evidence: "no G0 case measures it" };
    inputs.mutation = null;
    expect(states(inputs)).toEqual({ ...ALL, P3: "unmeasured", P7: "unmeasured" });
    const verdict = policyVerdict(inputs, META);
    expect(verdict.verdict).toBe("unmeasured");
    expect(verdict.conditions.find((c) => c.id === "P7")!.evidence).toContain("scenarioWriter: no G0 case measures it");
  });
});

describe("the verdict at freeze", () => {
  it("is written beside the approval for each file, decides nothing, and policy show reads it", async () => {
    const session = await briefed();
    rmSync(join(session.root, ".sherpa", "ir"), { recursive: true });
    await api.irWrite(session, "notes");
    await api.scenarioPropose(session, "notes.feature");
    for (const id of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) {
      await approveAs(session, "G2", id);
      expect((await api.irFreeze(session, id)).frozen, id).toBeDefined();
    }
    const [feature] = api.policyShow(session.root, "notes.feature");
    const by = Object.fromEntries(feature!.conditions.map((c) => [c.id, c]));
    expect(feature).toMatchObject({ ir: "notes.feature", version: "0.1.0", shadow: true });
    expect(feature!.approval).toMatch(/^G2-notes\.feature-/);
    // The scenarios came from the scenario writer, were in the packet the owner signed, and the freeze locked them.
    expect(by["P2"]!.holds).toBe("holds");
    expect(by["P1"]!.holds).toBe("holds");
    // The scenario writer has no G0 case yet, and the sample's baseline was accepted before the prompts of M7.
    expect(by["P7"]!.holds).toBe("fails");
    expect(by["P7"]!.evidence.join(" ")).toMatch(/G0 has not seen the prompts/);
    // A port is an exception a person signs; a domain file has no scenarios to judge.
    const [port] = api.policyShow(session.root, "notes.note-store");
    expect(port!.conditions.find((c) => c.id === "P6")!.holds).toBe("fails");
    const [domain] = api.policyShow(session.root, "notes.domain", "0.1.0");
    expect(domain!.conditions.find((c) => c.id === "P2")!.evidence).toEqual(["a domain file has no scenarios"]);
    expect(() => api.policyShow(session.root, "notes.domain", "9.9.9")).toThrow(/no verdict of the policy/);
  }, 120000);
});

describe("the probe", () => {
  it("reads the YAML once and the Markdown view once", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store");
    await api.gateRun(session, "G2", "notes.feature");
    const first = session.provider.calls.find((c) => c.label === "g2.probe:notes.feature:ios:1")!;
    const second = session.provider.calls.find((c) => c.label === "g2.probe:notes.feature:ios:2")!;
    expect(dataOf(first).map((d) => d.source)).toContain(".sherpa/ir/notes.feature.yaml");
    const sources = dataOf(second).map((d) => d.source);
    expect(sources).toContain(".sherpa/views/notes.feature.md");
    expect(sources).not.toContain(".sherpa/ir/notes.feature.yaml");
    expect(dataOf(second).find((d) => d.source === ".sherpa/views/notes.feature.md")!.text).toMatch(/^# /m);
  });
});
