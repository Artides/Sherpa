import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { readLines } from "../src/core/store.js";
import { NOW, sampleCopy, standIn } from "./support/stand-in.js";
import { approveAs, freezeAs } from "./support/signers.js";

describe("the spec side, end to end on the notes sample", () => {
  it("goes from the interview fixture to four frozen IR files", async () => {
    const root = sampleCopy({ ir: false });
    const provider = standIn(root);
    const session: api.Session = { root, provider, runId: "flow", now: NOW };

    const interviewed = await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    expect(interviewed.diagnostics).toEqual([]);
    expect(interviewed.turns).toBe(17);

    const g1 = await api.gateRun(session, "G1", "notes");
    expect(g1.status).toBe("needs-human");
    expect(g1.layers.map((l) => l.status)).toEqual(["pass", "pass", "needs-human"]);
    const approved = await approveAs(session, "G1", "notes");
    expect(approved.result.status).toBe("pass");

    const written = await api.irWrite(session, "notes");
    expect(written.diagnostics).toEqual([]);
    expect(written.ok).toBe(true);
    expect(written.files.length).toBe(4);
    await api.scenarioPropose(session, "notes.feature");

    for (const id of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) {
      const before = await freezeAs(session, id);
      expect(before.result.status, `${id}: ${JSON.stringify(before.result.layers.at(-1))}`).toBe("needs-human");
      expect(before.result.layers.map((l) => l.name)).toEqual(["deterministic", "verifier", "implementer-proxy probe", "risk-based review", "green light"]);
      await approveAs(session, "G2", id);
      const { result, frozen } = await freezeAs(session, id);
      expect(result.status).toBe("pass");
      expect(frozen?.version).toBe("0.1.0");
      expect(existsSync(join(root, ".sherpa", "ir", "frozen", id, "0.1.0.yaml"))).toBe(true);
      expect(existsSync(join(root, ".sherpa", "tests", id, "0.1.0", "vectors.json"))).toBe(true);
    }
    const vectors = JSON.parse(readFileSync(join(root, ".sherpa", "tests", "notes.feature", "0.1.0", "vectors.json"), "utf8"));
    expect(vectors.scenarios.length).toBe(12);
    expect(api.irCheck(root).diagnostics).toEqual([]);

    const status = api.status(root) as any;
    expect(status.irs.every((ir: any) => ir.status === "frozen" && ir.greenLight)).toBe(true);
    expect(status.briefs[0].confirmed).toBeTruthy();
    // Every model call is in the run log with its cost.
    const calls = readLines(join(root, ".sherpa", "runs", "flow.jsonl")).filter((e) => e["event"] === "call");
    expect(calls.length).toBeGreaterThan(provider.calls.length - 1);
    expect(calls.every((c) => typeof c["costUsd"] === "number" && typeof c["promptHash"] === "string" && typeof c["model"] === "string")).toBe(true);
    expect(calls.filter((c) => !c["cached"]).length).toBe(provider.calls.length);
  }, 60000);
});
