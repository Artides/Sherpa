import { appendFileSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { frozenSample } from "./support/code-side.js";

const implementCalls = (session: { provider: { calls: { label: string }[] } }) => session.provider.calls.filter((c) => c.label.startsWith("implement:")).length;
const LOCK = "generated/ios/sherpa.lock.json";

describe("the cold proof's harness (0073)", () => {
  it("chooses units where behaviour lives, a unit a repair wrote first, and writes only those from nothing k times", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");

    const byLength = api.coldProofUnits(session.root, "ios", 3);
    expect(byLength).toHaveLength(3);
    expect(byLength.every((c) => ["machine", "screenModel", "useCase", "screenView"].includes(c.kind))).toBe(true);
    expect(byLength.every((c) => /^its slice of the IR is \d+ characters long$/.test(c.why))).toBe(true);
    // A unit a repair wrote, as a run log records it, comes first whatever its length.
    mkdirSync(join(session.root, ".sherpa/runs"), { recursive: true });
    appendFileSync(join(session.root, ".sherpa/runs/earlier.jsonl"), `${JSON.stringify({ event: "repair-write", target: "ios", ir: "notes.feature", unit: "notes.feature/useCase/createNote", role: "escalationImplementer" })}\n`);
    const chosen = api.coldProofUnits(session.root, "ios", 3);
    expect(chosen[0]).toMatchObject({ unit: "notes.feature/useCase/createNote", why: "a repair wrote it 1 time(s) in the runs on record" });

    const lock = readFileSync(join(session.root, LOCK), "utf8");
    const before = implementCalls(session);
    const proof = await api.coldProof(session, "ios", { k: 2, units: [chosen[0]!.unit] });
    // Only the chosen unit is written again, once per run; everything else is reused as it is.
    expect(implementCalls(session) - before).toBe(2);
    expect(proof.runs).toHaveLength(2);
    expect(proof.runs.every((r) => r.units.length === 1 && r.units[0]!.how === "model" && r.units[0]!.firstPass)).toBe(true);
    expect(proof.holds).toBe(true);
    expect(parse(readFileSync(join(session.root, proof.report), "utf8"))).toMatchObject({ target: "ios", k: 2, holds: true });
    // The project's tree and lock are untouched: the proof ran on copies.
    expect(readFileSync(join(session.root, LOCK), "utf8")).toBe(lock);
  }, 240_000);

  it("refuses a unit it cannot write from nothing", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    await expect(api.coldProof(session, "ios", { k: 1, units: ["notes.feature/strings/Strings"] })).rejects.toThrow(/not a unit the cold proof can write from nothing/);
  }, 120_000);
});
