import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { frozenSample } from "./support/code-side.js";
import { edit, freeze, IR, type Override } from "./support/stand-in.js";

const GEN = "generated/ios";
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers[0]!.diagnostics.map((d) => d.ruleId);

async function generated(override?: Override) {
  const session = await frozenSample(override);
  const result = await api.generateRun(session, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
  return session;
}

describe("G3 layer 1, deterministic", () => {
  it("passes the generated sample and hands a traceability report to the person", async () => {
    const session = await generated();
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers.map((l) => [l.name, l.status])).toEqual([["deterministic", "pass"], ["verifier", "pass"], ["risk-based review", "stub"], ["human", "needs-human"]]);
    expect(gate.status).toBe("needs-human");
    const report = parse(readFileSync(join(session.root, ".sherpa/reports/trace-notes.feature-ios.yaml"), "utf8"));
    expect(report.scenarios.length).toBe(11);
    expect(report.scenarios.every((s: any) => s.passed && s.test === `NotesFeatureTests/ScenarioTests/test_${s.scenario}`)).toBe(true);
    const saveNew = report.elements.find((e: any) => e.element === "saveNew");
    expect(saveNew).toMatchObject({ unit: "notes.feature/screenModel/NoteEdit", file: `${GEN}/Sources/NotesFeature/NoteEditModel.swift` });
    expect(saveNew.line).toBeGreaterThan(1);
    expect(gate.packet).toMatchObject({ ir: "notes.feature", target: "ios", traced: { scenarios: 11 }, risk: { review: "not required" } });
    expect((gate.packet!["files"] as any).model.length).toBe(8);
  });

  it("refuses an IR that is not frozen, and one the pack generates nothing from", async () => {
    const session = await generated();
    expect(rules(await api.gateRun(session, "G3", "notes.app@ios"))).toEqual(["g3/frozen"]);
    api.irBump(session.root, "notes.feature", "patch");
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.status).toBe("fail");
    expect(gate.layers[0]!.diagnostics[0]!.message).toMatch(/not frozen/);
    await expect(api.gateRun(session, "G3", "notes.feature")).rejects.toThrow(/<ir>@<target>/);
  });

  it("refuses code that is not generated yet: a stub is a placeholder", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios", "notes.domain");
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(new Set(rules(gate))).toEqual(new Set(["generated/stub"]));
    expect(session.tools.ran.filter((r) => r === "build").length).toBe(1);
  });

  it("refuses a generated file edited by hand, whoever wrote it, and a file whose lock entry is gone", async () => {
    const session = await generated();
    const model = join(session.root, GEN, "Sources/NotesFeature/CreateNote.swift");
    writeFileSync(model, readFileSync(model, "utf8").replace("made()", "made() // tuned by hand"));
    const template = join(session.root, GEN, "Sources/NotesFeature/Strings.swift");
    writeFileSync(template, `${readFileSync(template, "utf8")}\n// a note`);
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[0]!.diagnostics.map((d) => [d.file, d.ruleId])).toEqual([[`${GEN}/Sources/NotesFeature/Strings.swift`, "generated/edited"], [`${GEN}/Sources/NotesFeature/CreateNote.swift`, "generated/edited"]]);
    expect(gate.layers[0]!.diagnostics[0]!.message).toMatch(/never edited by hand/);
  });

  it("refuses code generated from another version of the IR than the frozen one", async () => {
    const session = await generated();
    api.irBump(session.root, "notes.domain", "patch");
    edit(session.root, IR("notes.domain"), (d) => (d.stateMachines[0].transitions[0].description = "A draft is stored for the first time."));
    await freeze(session, "notes.domain");
    expect(rules(await api.gateRun(session, "G3", "notes.domain@ios"))).toContain("generated/stale");
  });

  it("fails when the build fails, with the compiler's findings", async () => {
    const session = await generated();
    session.tools.build = { code: 65, output: `${join(session.root, GEN)}/Sources/NotesFeature/CreateNote.swift:14:9: error: cannot find 'made' in scope` };
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[0]!.diagnostics).toMatchObject([{ file: `${GEN}/Sources/NotesFeature/CreateNote.swift`, ruleId: "g3/build", range: { start: { line: 13 } }, message: "cannot find 'made' in scope" }]);
  });

  it("fails when a test fails, and when the test of a scenario did not run", async () => {
    const session = await generated();
    session.tools.test = { code: 65, output: "Test Case '-[NotesFeatureTests.ScenarioTests test_createANote]' failed (0.1 seconds).\n/x/ScenarioTests.swift:40: error: -[NotesFeatureTests.ScenarioTests test_createANote] : createANote step 3: state is editing, the IR says saving" };
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toEqual(["g3/test"]);
    session.tools.test = { code: 0, output: "Test Case '-[NotesFeatureTests.ScenarioTests test_createANote]' passed (0.1 seconds)." };
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(new Set(rules(gate))).toEqual(new Set(["trace/scenario"]));
    expect(gate.layers[0]!.diagnostics.length).toBe(10);
  });

  it("checks what the hand-written module of a port really does against the postconditions of the IR", async () => {
    const session = await generated();
    const ok = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(ok.layers[0]!.status).toBe("pass");
    expect(ok.packet!["contract"]).toMatchObject({ module: "native/ios/NoteStore", owner: "notes-platform-team", calls: 17 });

    session.tools.contract = (lines) => lines.map((l) => (l.includes('"operation":"save"') ? l.replace(/"result":\{([^}]*)"id":"[^"]*"/, '"result":{$1"id":""') : l));
    const broken = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(new Set(rules(broken))).toEqual(new Set(["contract/broken"]));
    expect(broken.layers[0]!.diagnostics[0]!.message).toMatch(/breaks the postcondition hasId/);

    session.tools.contract = (lines) => lines.slice(1);
    expect((await api.gateRun(session, "G3", "notes.note-store@ios")).layers[0]!.diagnostics[0]!.message).toMatch(/gave no observation/);

    delete session.tools.contract;
    rmSync(join(session.root, "native"), { recursive: true });
    expect(rules(await api.gateRun(session, "G3", "notes.note-store@ios"))).toEqual(["contract/module"]);
  });
});

describe("G3 layer 2, verifier", () => {
  it("asks one statement of the checklist about one file per call, with the file and its slice of the IR", async () => {
    const session = await generated();
    await api.gateRun(session, "G3", "notes.feature@ios");
    const calls = session.provider.calls.filter((c) => c.label.startsWith("g3.skill:"));
    // Two views with five items, two state holders with one, four use cases with one; and the team's code-side rule TR-3 on each of the eight.
    expect(calls.length).toBe(2 * 5 + 2 * 1 + 4 * 1 + 8);
    expect(calls.filter((c) => c.label.endsWith(":TR-3")).length).toBe(8);
    expect(calls.every((c) => c.model === "claude-haiku-5-5")).toBe(true);
    const call = calls.find((c) => c.label.endsWith("NoteEditView.swift:IOS-S4"))!;
    expect(call.system.map((p) => p.text).join("\n")).toContain("struct NoteEditView");
    expect(call.messages[0]!.content).toContain("No text the user can read or hear is written in the view");
  });

  it("a finding blocks when its quote is in the file; the author may reject it, and after two rounds a person decides", async () => {
    const session = await generated((call) => (call.label.endsWith("NoteListView.swift:IOS-S5") ? { label: call.label, output: { holds: false, quote: "public struct NoteListView: View", reason: "The view keeps the list of notes itself." } } : undefined));
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.status).toBe("fail");
    expect(gate.layers[1]).toMatchObject({ name: "verifier", status: "fail", findings: [{ id: "g3.skill:IOS-S5:Sources/NotesFeature/NoteListView.swift", severity: "blocking", status: "open", evidence: { verified: true } }] });
    expect(gate.layers.length).toBe(2);
  });

  it("a finding whose quote is not in the file does not block: it goes to the person as advice", async () => {
    const session = await generated((call) => (call.label.endsWith("NoteListView.swift:IOS-S5") ? { label: call.label, output: { holds: false, quote: "@State var notes: [Note] = []", reason: "The view keeps the list of notes itself." } } : undefined));
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[1]).toMatchObject({ status: "pass", findings: [{ severity: "advisory", evidence: { verified: false } }] });
    expect(gate.status).toBe("needs-human");
    expect((gate.packet!["findings"] as any[]).length).toBe(1);
  });
});

describe("G3 layers 3 and 4", () => {
  it("layer 3 is a stub and says so; for a high-risk IR the reviewer is told the review did not run", async () => {
    const session = await generated();
    const gate = await api.gateRun(session, "G3", "notes.domain@ios");
    expect(gate.layers[2]).toMatchObject({ name: "risk-based review", status: "stub", note: expect.stringMatching(/not built yet/) });
  });

  it("a person approves with the report in hand; the approval is bound to the code and to the module people own", async () => {
    const session = await generated();
    const first = await api.gateApprove(session, "G3", "notes.note-store@ios", "sample reviewer");
    expect(first.approval).toMatchObject({ gate: "G3", artifact: "notes.note-store@ios", by: "sample reviewer" });
    expect(first.result.status).toBe("pass");
    expect((await api.gateRun(session, "G3", "notes.note-store@ios")).status).toBe("pass");

    const store = join(session.root, "native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift");
    writeFileSync(store, `${readFileSync(store, "utf8")}\n// changed after the approval\n`);
    const after = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(after.status).toBe("needs-human");
    expect(after.artifactHash).not.toBe(first.result.artifactHash);
  });

  it("no approval is recorded while a lower layer fails", async () => {
    const session = await generated();
    session.tools.build = { code: 65, output: "error: build failed" };
    const { result, approval } = await api.gateApprove(session, "G3", "notes.domain@ios", "sample reviewer");
    expect(approval).toBeUndefined();
    expect(result.status).toBe("fail");
  });
});
