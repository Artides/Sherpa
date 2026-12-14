import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { planTarget } from "../src/core/generate/plan.js";
import { oracleProblems } from "../src/core/interpreter/oracle.js";
import { MAX_EVENTS, ORACLE_VERSION, WALKS, buildWalks, walkSelfTest } from "../src/core/interpreter/walks.js";
import { Workspace } from "../src/core/workspace.js";
import { frozenSample } from "./support/code-side.js";
import { EXAMPLE, IR, edit } from "./support/stand-in.js";

const sample = () => Workspace.load(EXAMPLE);
const TESTS = ".sherpa/tests/notes.feature/0.1.0";
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers[0]!.diagnostics.map((d) => d.ruleId);

async function generated() {
  const session = await frozenSample();
  const result = await api.generateRun(session, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
  return session;
}

/** Changes one stored oracle file of the copy as a hand would. */
function tamper(root: string, kind: "vectors" | "walks", change: (data: any) => void): void {
  const path = join(root, TESTS, `${kind}.json`);
  const data = JSON.parse(readFileSync(path, "utf8"));
  change(data);
  writeFileSync(path, `${JSON.stringify(data, null, 2)}\n`);
}

describe("the random walks", () => {
  it("are thirty distinct walks of at most twelve events, the same on every run, from a seed of the IR's content", () => {
    const ws = sample();
    const file = ws.file("notes.feature")!;
    const walks = buildWalks(ws, file);
    expect(walks.walks.length).toBe(WALKS);
    expect(walks.walks.map((w) => w.id)).toEqual(Array.from({ length: WALKS }, (_, i) => `walk${String(i + 1).padStart(2, "0")}`));
    expect(walks.walks.every((w) => w.steps.length <= MAX_EVENTS && w.records.length === w.steps.length + 1)).toBe(true);
    expect(new Set(walks.walks.map((w) => JSON.stringify(w.records))).size).toBe(WALKS);
    expect(walks.oracle).toBe(ORACLE_VERSION);
    // Determinism: the same IR gives the same bytes.
    expect(JSON.stringify(buildWalks(sample(), sample().file("notes.feature")!))).toBe(JSON.stringify(walks));
    // Port answers are drawn from the contract: both outcomes appear, a value and a declared error.
    const answers = walks.walks.flatMap((w) => w.ports);
    expect(answers.some((a) => a["fails"] === "Unavailable")).toBe(true);
    expect(answers.some((a) => a["returns"] !== undefined && a["returns"] !== "[]")).toBe(true);
  });

  it("notice at least 80% of the mutants of the sample's feature (the self-test)", () => {
    const ws = sample();
    const file = ws.file("notes.feature")!;
    const test = walkSelfTest(ws, file, buildWalks(ws, file));
    expect(test.counted).toBeGreaterThan(40);
    expect(test.score).toBeGreaterThanOrEqual(0.8);
  });

  it("the stored oracles of the sample are what this engine computes (the golden test: a change of the outputs needs a new oracle version)", () => {
    const ws = sample();
    for (const id of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) expect(oracleProblems(ws, ws.file(id)!), id).toEqual([]);
    expect(existsSync(join(EXAMPLE, ".sherpa/tests/notes.feature/0.2.0/walks.json"))).toBe(true);
  });

  it("enter the feature's scenario tests and vectors, and change the key of no model unit", async () => {
    const session = await frozenSample();
    const with_ = planTarget(Workspace.load(session.root), "ios");
    const keys = (plan: typeof with_, writer: string) => Object.fromEntries(plan.units.filter((u) => u.writer === writer).map((u) => [u.path, u.key]));
    const tests = with_.units.find((u) => u.ir === "notes.feature" && u.kind === "scenarioTests")!;
    const vectors = with_.units.find((u) => u.ir === "notes.feature" && u.kind === "featureVectors")!;
    expect(tests.content).toContain("func test_walk01()");
    expect(tests.content).toContain("func test_walk30()");
    expect(JSON.parse(vectors.content).scenarios.map((s: any) => s.id)).toContain("walk30");
    rmSync(join(session.root, TESTS, "walks.json"));
    const without = planTarget(Workspace.load(session.root), "ios");
    expect(keys(without, "model")).toEqual(keys(with_, "model"));
    expect(without.units.find((u) => u.ir === "notes.feature" && u.kind === "scenarioTests")!.content).not.toContain("test_walk01");
  });

  it("are written at freeze beside the vectors, which carry the oracle version", async () => {
    const session = await frozenSample();
    const walks = JSON.parse(readFileSync(join(session.root, TESTS, "walks.json"), "utf8"));
    const vectors = JSON.parse(readFileSync(join(session.root, TESTS, "vectors.json"), "utf8"));
    expect(walks).toMatchObject({ oracle: ORACLE_VERSION, ir: "notes.feature", version: "0.1.0" });
    expect(walks.walks.length).toBe(WALKS);
    expect(vectors.oracle).toBe(ORACLE_VERSION);
    // A domain has no walks.
    expect(existsSync(join(session.root, ".sherpa/tests/notes.domain/0.1.0/walks.json"))).toBe(false);
  });
});

describe("the stored oracles at the entry of G3", () => {
  it("a record edited by hand in vectors.json or in walks.json fails with oracle/edited", async () => {
    const session = await generated();
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).not.toContain("oracle/edited");
    tamper(session.root, "walks", (d) => (d.walks[3].records[0].state = "tampered"));
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toContain("oracle/edited");
    api.oracleWrite(session.root, "notes.feature", "walks");
    tamper(session.root, "vectors", (d) => (d.scenarios[0].records[0].visible = []));
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toContain("oracle/edited");
  });

  it("another oracle version fails with oracle/version and changes nothing; the rewrite command makes the gate green again", async () => {
    const session = await generated();
    // As if the engine's oracle version had moved on: the stored files name another one.
    tamper(session.root, "walks", (d) => (d.oracle = "0.9.0"));
    const before = readFileSync(join(session.root, TESTS, "walks.json"), "utf8");
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(rules(gate)).toContain("oracle/version");
    expect(rules(gate)).not.toContain("oracle/edited");
    expect(gate.layers[0]!.diagnostics.find((d) => d.ruleId === "oracle/version")!.message).toContain("sherpa walks write notes.feature");
    // Nothing was computed again or written: the stored file and the tests generated from it are as they were.
    expect(readFileSync(join(session.root, TESTS, "walks.json"), "utf8")).toBe(before);
    const rewrite = api.oracleWrite(session.root, "notes.feature", "walks");
    expect(rewrite).toMatchObject({ changed: true, records: [] });
    expect(await api.generateRun(session, "ios")).toMatchObject({ ok: true });
    const after = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(rules(after)).toEqual([]);
  });

  it("a change of the interpreter after the freeze changes neither walks.json nor the test files", async () => {
    const session = await generated();
    // The stored walks stand for what an older interpreter computed: generate reads them, never computes them.
    tamper(session.root, "walks", (d) => {
      d.oracle = "0.9.0";
      d.walks[0].title = "Random walk 1, as an older engine wrote it";
    });
    const plan = planTarget(Workspace.load(session.root), "ios");
    expect(plan.units.find((u) => u.ir === "notes.feature" && u.kind === "scenarioTests")!.content).toContain("Random walk 1, as an older engine wrote it");
  });

  it("a walk with no test, or whose test did not run, fails with trace/walk", async () => {
    const session = await generated();
    session.tools.test = { code: 0, output: "Test Case '-[NotesFeatureTests.ScenarioTests test_createANote]' passed (0.1 seconds)." };
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(rules(gate).filter((r) => r === "trace/walk").length).toBe(WALKS);
    // A walk the tests do not name: the stored walks grew after the code was generated.
    tamper(session.root, "walks", (d) => d.walks.push({ ...d.walks[0], id: "walk31" }));
    const missing = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(missing.layers[0]!.diagnostics.find((d) => d.ruleId === "trace/walk" && d.message.includes("walk31"))!.message).toBe("the walk walk31 has no test");
  });

  it("shows the walks as one line in the traceability report and the packet", async () => {
    const session = await generated();
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.packet).toMatchObject({ traced: { scenarios: 12, walks: WALKS } });
    const report = readFileSync(join(session.root, ".sherpa/reports/trace-notes.feature-ios.yaml"), "utf8");
    expect(report).toMatch(/walks:\n {2}count: 30\n {2}seed: sha256:[0-9a-f]+\n {2}passed: 30/);
    expect(report).not.toContain("test_walk");
  });
});

describe("G2 and the walks", () => {
  it("refuses a written scenario named like a walk", async () => {
    const session = await frozenSample();
    api.irBump(session.root, "notes.feature", "patch");
    edit(session.root, IR("notes.feature"), (d) => (d.scenarios[0].id = "walk07"));
    expect(api.irCheck(session.root).diagnostics.map((d) => d.ruleId)).toContain("walks/reserved");
  });
});
