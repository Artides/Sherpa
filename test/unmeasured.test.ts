import { describe, expect, it, vi } from "vitest";
import * as api from "../src/core/api.js";
import { briefed, freeze } from "./support/stand-in.js";

// The engine's golden cases, with the cases of the verifier taken away: the verifier is then a judge no G0 case measures.
vi.mock("../src/core/eval/run.js", async (original) => {
  const real = await original<typeof import("../src/core/eval/run.js")>();
  return { ...real, loadCases: (root: string, projectOnly?: boolean) => real.loadCases(root, projectOnly).filter((c) => c["kind"] !== "verifier") };
});

/** The verifier says the rule TR-2 is broken by the load failure message, with a quote the file holds. */
const breaks = (call: { label: string }) =>
  call.label === "g2.rule:notes.feature:TR-2" ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "loadError", quote: "id: loadError", reason: "seeded" }] } } : undefined;

describe("a judge without a G0 case (0076)", () => {
  it("produces no blocking finding: what it finds is advisory, asked of a person (S2-02), and the gate is not stopped by it", async () => {
    const session = await briefed(breaks);
    await freeze(session, "notes.domain", "notes.note-store");
    const result = await api.gateRun(session, "G2", "notes.feature");
    const found = result.layers.flatMap((l) => l.findings).filter((f) => f.id === "g2.rule:TR-2:loadError");
    expect(found).toHaveLength(1);
    expect(found[0]!.severity).toBe("advisory");
    expect(found[0]).toMatchObject({ status: "escalated", advisoryWhy: "unmeasured", ask: { about: "notes.feature" } });
    // It waits for a person's answer, blocks nothing, and the later layers run in the same review.
    expect(result.layers.find((l) => l.name === "verifier")!.status).toBe("needs-human");
    expect(result.layers.map((l) => l.name)).toEqual(["deterministic", "verifier", "implementer-proxy probe", "risk-based review", "green light"]);
    expect(result.status).toBe("needs-human");
  });
});
