import { describe, expect, it } from "vitest";
import { settle, type Flag } from "../src/core/gates/findings.js";

const quote = (text: string) => ({ kind: "quote" as const, quote: text, source: "notes.feature.yaml" });
const flag = (over: Partial<Flag>): Flag => ({ id: "f", check: "g2.rule", layer: "verifier", element: "NoteList", message: "m", evidence: quote("a line"), blocks: true, verified: true, ...over });

/** The audit's settle-demo cases (docs/followup/audit/judges-gates.md J-1), each with the reason it did not block (S0-04). */
describe("settle says why a finding did not block (S0-04, J-1)", () => {
  it("dedupe: flags of one ID are one finding, and a blocking flag wins over an advisory one before it (S2-02)", () => {
    const { kept } = settle([flag({ id: "r", verified: false }), flag({ id: "r", verified: true })]);
    expect(kept).toHaveLength(1);
    expect(kept[0]).toMatchObject({ severity: "blocking", merged: 1 });
    expect(kept[0]!.advisoryWhy).toBeUndefined();
  });

  it("a flag merged into a blocking one is counted, and the kept one blocks", () => {
    const { kept } = settle([flag({ id: "r" }), flag({ id: "r", verified: false })]);
    expect(kept[0]).toMatchObject({ severity: "blocking", merged: 1 });
    expect(kept[0]!.advisoryWhy).toBeUndefined();
  });

  it("the reviewer on an element of a required file: element-not-own", () => {
    const { kept } = settle([flag({ layer: "risk", check: "risk", verified: false, why: "element-not-own" })]);
    expect(kept[0]).toMatchObject({ severity: "advisory", advisoryWhy: "element-not-own" });
  });

  it("the reviewer's own blocking: false: author-flag", () => {
    const { kept } = settle([flag({ layer: "risk", check: "risk", blocks: false, why: "author-flag" })]);
    expect(kept[0]).toMatchObject({ severity: "advisory", advisoryWhy: "author-flag" });
  });

  it("an uncovered requirement (coverage never blocks): by-design", () => {
    const { kept } = settle([flag({ check: "g2.coverage", blocks: false, evidence: { kind: "check", detail: "no element covers it" } })]);
    expect(kept[0]).toMatchObject({ severity: "advisory", advisoryWhy: "by-design" });
  });

  it("a rule whose quote is not in the file: evidence-not-found", () => {
    const { kept } = settle([flag({ verified: false })]);
    expect(kept[0]).toMatchObject({ severity: "advisory", advisoryWhy: "evidence-not-found" });
  });

  it("an empty quote is discarded, and a guess blocks with no reason", () => {
    expect(settle([flag({ evidence: quote("  ") })])).toEqual({ kept: [], discarded: 1 });
    const { kept } = settle([flag({ layer: "probe", check: "g2.probe", verified: false, evidence: { kind: "check", detail: "asked" }, question: { calls: 2, raised: 1, blocking: 0 } })]);
    expect(kept[0]!.severity).toBe("blocking");
    expect(kept[0]!.advisoryWhy).toBeUndefined();
  });
});
