import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { FROZEN, frozenSample, writtenFrom } from "./support/code-side.js";
import { edit, freeze, IR, type Override } from "./support/stand-in.js";
import { OWNER, approveAs } from "./support/signers.js";

const GEN = "generated/ios";
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers[0]!.diagnostics.map((d) => d.ruleId);

async function generated(override?: Override) {
  const session = await frozenSample(override);
  const result = await api.generateRun(session, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
  return session;
}

describe("G3 layer 1, deterministic", () => {
  it("passes the generated sample on programs alone, and writes a traceability report (0183)", async () => {
    const session = await generated();
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers.map((l) => [l.name, l.status])).toEqual([["deterministic", "pass"], ["verifier", "pass"], ["risk-based review", "pass"]]);
    // G3 has no person: its programs pass, and a flow's green light records the verdict (S2-05).
    expect(gate.status).toBe("pass");
    const report = parse(readFileSync(join(session.root, ".sherpa/reports/trace-notes.feature-ios.yaml"), "utf8"));
    expect(report.scenarios.length).toBe(12);
    expect(report.scenarios.every((s: any) => s.passed && s.test === `generated/ios/Tests/NotesFeatureTests/ScenarioTests.swift#test_${s.scenario}`)).toBe(true);
    const saveNew = report.elements.find((e: any) => e.element === "saveNew");
    expect(saveNew).toMatchObject({ unit: "notes.feature/screenModel/NoteEdit", file: `${GEN}/Sources/NotesFeature/NoteEditModel.swift` });
    expect(saveNew.line).toBeGreaterThan(1);
    expect(gate.packet).toMatchObject({ ir: "notes.feature", target: "ios", traced: { scenarios: 12 }, risk: { review: "not required" } });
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
    expect(new Set(rules(gate))).toEqual(new Set(["trace/scenario", "trace/walk"]));
    expect(gate.layers[0]!.diagnostics.filter((d) => d.ruleId === "trace/scenario").length).toBe(11);
    // The walks' tests did not run either: each is named.
    expect(gate.layers[0]!.diagnostics.filter((d) => d.ruleId === "trace/walk").length).toBe(30);
  });

  it("checks what the hand-written module of a port really does against the postconditions of the IR", async () => {
    const session = await generated();
    const ok = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(ok.layers[0]!.status).toBe("pass");
    expect(ok.packet!["contract"]).toMatchObject({ module: "native/ios/NoteStore", owner: "notes-platform-team", calls: 19 });

    session.tools.contract = (lines) => lines.map((l) => (l.includes('"operation":"save"') ? l.replace(/"result":\{([^}]*)"id":"[^"]*"/, '"result":{$1"id":""') : l));
    const broken = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(new Set(rules(broken))).toEqual(new Set(["contract/broken"]));
    expect(broken.layers[0]!.diagnostics[0]!.message).toMatch(/breaks the postcondition hasId/);

    session.tools.contract = (lines) => lines.slice(1);
    expect((await api.gateRun(session, "G3", "notes.note-store@ios")).layers[0]!.diagnostics[0]!.message).toMatch(/gave no observation/);

    // A module that does not build gives one finding with the tool's words, and the command ran inside the module, by an absolute path.
    delete session.tools.contract;
    session.tools.contractFails = { code: 65, output: "error: no such module 'NotesNoteStore'" };
    const silent = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(silent.layers[0]!.diagnostics.map((d) => [d.ruleId, d.message])).toEqual([["contract/tests", "the contract test of the module did not run: error: no such module 'NotesNoteStore'"]]);
    expect(session.tools.cwds.at(-1)).toBe(resolve(session.root, "native/ios/NoteStore"));
    delete session.tools.contractFails;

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

  it("a finding whose quote is not in the file does not block: it is advice in the packet", async () => {
    const session = await generated((call) => (call.label.endsWith("NoteListView.swift:IOS-S5") ? { label: call.label, output: { holds: false, quote: "@State var notes: [Note] = []", reason: "The view keeps the list of notes itself." } } : undefined));
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[1]).toMatchObject({ status: "pass", findings: [{ severity: "advisory", evidence: { verified: false } }] });
    expect(gate.status).toBe("pass");
    expect((gate.packet!["findings"] as any[]).length).toBe(1);
  });
});

describe("G3 layer 3", () => {
  it("layer 3: the high-risk reviewer reads the code of a high-risk IR with the module people wrote; a finding blocks only with words a program finds", async () => {
    let answer: unknown[] = [];
    const session = await generated((call) => (call.label === "g3.risk:notes.note-store@ios" ? { label: call.label, output: { findings: answer } } : undefined));
    const low = await api.gateRun(session, "G3", "notes.domain@ios");
    expect(low.layers[2]).toMatchObject({ name: "risk-based review", status: "pass", note: "not required: this IR is not high risk" });
    expect(session.provider.calls.some((c) => c.label.startsWith("g3.risk:"))).toBe(false);

    const store = "native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift";
    const quote = readFileSync(join(session.root, store), "utf8").split("\n").find((l) => l.trim().length > 20)!.trim();
    answer = [
      { element: "native/ios/NoteStore", area: "data", source: store, quote, blocking: true, reason: "The write is not atomic." },
      { element: "NoteStore", area: "concurrency", source: store, quote: "words that are not there", blocking: true, reason: "r" },
    ];
    const gate = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(gate.layers.map((l) => l.status)).toEqual(["pass", "pass", "fail"]);
    expect(gate.layers[2]!.findings.map((f) => [f.id, f.severity])).toEqual([["g3.risk:data:native/ios/NoteStore", "blocking"], ["g3.risk:concurrency:NoteStore", "advisory"]]);
    const call = session.provider.calls.find((c) => c.label === "g3.risk:notes.note-store@ios")!;
    expect(call.model).toBe("claude-fable-5-2");
    const given = call.messages.map((m) => (typeof m.content === "string" ? m.content : JSON.stringify(m.content))).join("\n");
    expect(given).toContain(store);
    expect(given).toMatch(/generated\/ios\//);

    // A person's decision on a finding of G3, whose artifact names a target, finds the decision log of the IR.
    // It gets as far as the rule of the rounds, which is past the log.
    expect(() => api.findingDecide(session.root, "G3", "notes.note-store@ios", "g3.risk:concurrency:NoteStore", "dismiss", "Not a finding.", OWNER)).toThrow(/a person decides only after the rounds/);

    // The author accepts and the people who own the module fix it: the review reads the new code, and finds nothing.
    api.findingAnswer(session.root, "G3", "notes.note-store@ios", "g3.risk:data:native/ios/NoteStore", "accept");
    writeFileSync(join(session.root, store), readFileSync(join(session.root, store), "utf8") + "\n// The write is atomic now.\n");
    answer = [];
    const again = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(again.layers.map((l) => l.status)).toEqual(["pass", "pass", "pass"]);
    expect(session.provider.calls.filter((c) => c.label === "g3.risk:notes.note-store@ios").length).toBe(2);
  });
});

describe("the same frozen IR on Android, with the Jetpack Compose pack", () => {
  const AND = "generated/android";
  const read = (root: string, path: string) => readFileSync(join(root, path), "utf8");

  async function generatedAndroid(override?: Override) {
    const session = await frozenSample(override);
    const result = await api.generateRun(session, "android");
    return { session, result };
  }

  it("generates a Gradle project from the IR files that gave the Swift package, without touching them", async () => {
    const session = await frozenSample();
    const frozen = FROZEN.map((id) => read(session.root, `.sherpa/ir/frozen/${id}/0.1.0.yaml`));
    expect((await api.generateRun(session, "ios")).ok).toBe(true);
    const result = await api.generateRun(session, "android");
    expect(result.ok).toBe(true);
    expect(FROZEN.map((id) => read(session.root, `.sherpa/ir/frozen/${id}/0.1.0.yaml`))).toEqual(frozen);

    const plan = api.generatePlan(session.root, "android");
    expect(plan.units.every((u) => u["state"] === "current")).toBe(true);
    expect(plan.units.filter((u) => u["writer"] === "model").length).toBe(10);
    expect(read(session.root, `${AND}/settings.gradle.kts`)).toContain('include(":notes-domain")\ninclude(":notes-note-store")\ninclude(":notes-feature")');
    expect(read(session.root, `${AND}/notes-feature/build.gradle.kts`)).toContain('api(project(":notes-domain"))\n    api(project(":notes-note-store"))');
    expect(read(session.root, `${AND}/notes-domain/src/main/kotlin/generated/notes/domain/NoteStatus.kt`)).toContain('@SerialName("draft")\n    Draft("draft"),');
    expect(read(session.root, `${AND}/notes-note-store/src/main/kotlin/generated/notes/notestore/NoteStore.kt`)).toContain("public suspend fun save(note: Note): NoteStoreResult<Note>");
    expect(read(session.root, `${AND}/notes-feature/src/main/kotlin/generated/notes/feature/Contracts.kt`)).toContain("public data class NoteTapped(public val note: Note) : NoteListEvent");
    expect(read(session.root, `${AND}/notes-feature/src/test/kotlin/generated/notes/feature/ScenarioTests.kt`)).toContain('fun test_createANote() = replay("createANote")');
    // A string table per language, the source language without a qualifier; an XML file carries the header as a comment.
    const strings = read(session.root, `${AND}/notes-feature/src/main/res/values-it/strings.xml`);
    expect(strings.split("\n")[1]).toMatch(/^<!-- Generated by sherpa\. Do not edit: change the IR\. ir notes\.feature@0\.1\.0 unit stringTable\/it /);
    expect(strings).toContain('<string name="listTitle">Note</string>');
    expect(read(session.root, `${AND}/notes-feature/src/main/res/values/strings.xml`)).toMatch(/<string name="noteRow">.*%1\$s.*<\/string>/);
    // The contract of the port is data for the module people own.
    const cases = JSON.parse(read(session.root, `${AND}/notes-note-store/src/main/resources/generated/notes/notestore/contract-cases.json`));
    expect(cases.map((c: any) => c.id)).toContain("in-order");
    // Both targets live side by side, each with its own lock.
    expect(api.generatePlan(session.root, "ios").units.every((u) => u["state"] === "current")).toBe(true);
    expect(session.tools.ran.filter((n) => n === "format").length).toBeGreaterThan(0);
  }, 60_000);

  it("passes G3 layer 1 on Android for the domain, the port with the module people own, and the feature", async () => {
    const { session, result } = await generatedAndroid();
    expect(result.ok).toBe(true);
    for (const id of FROZEN) {
      const gate = await api.gateRun(session, "G3", `${id}@android`);
      expect([id, ...gate.layers.map((l) => l.status)]).toEqual([id, "pass", "pass", "pass"]);
    }
    const report = parse(read(session.root, ".sherpa/reports/trace-notes.feature-android.yaml"));
    expect(report.scenarios.length).toBe(12);
    expect(report.scenarios.every((s: any) => s.passed && s.test === `${AND}/notes-feature/src/test/kotlin/generated/notes/feature/ScenarioTests.kt#test_${s.scenario}`)).toBe(true);
    const port = await api.gateRun(session, "G3", "notes.note-store@android");
    expect(port.packet!["contract"]).toMatchObject({ module: "native/android/notestore", calls: 19 });
    // A verdict on one target says nothing about the other.
    const approved = await approveAs(session, "G3", "notes.domain@android");
    expect(approved.result.status).toBe("pass");
    expect((await api.gateRun(session, "G3", "notes.domain@ios")).status).not.toBe("pass");
  }, 60_000);

  it("refuses Kotlin that breaks what a program can check: a type of its own, an import outside the architecture, a throw, a missing public declaration", async () => {
    const cases: [string, string, (c: string) => string, RegExp][] = [
      ["own type", "useCase/createNote", (c) => `${c}private enum class Kind { A, B }\n`, /AND-7/],
      ["import", "useCase/createNote", (c) => c.replace("\n\n", "\n\nimport java.io.File\n"), /may not import java\.io/],
      ["import of a sibling package of an allowed one", "screenView/NoteList", (c) => c.replace("import androidx.compose.runtime.Composable", "import androidx.compose.runtime.Composable\nimport androidx.navigation.NavType"), /may not import androidx\.navigation/],
      ["throw", "screenModel/NoteEdit", (c) => `${c}private fun fail(): Nothing = throw IllegalStateException()\n`, /AND-6/],
      ["missing declaration", "machine/NoteLifecycle", (c) => c.replace("public fun apply(", "internal fun apply("), /the public declaration "fun apply" of the stub is missing/],
    ];
    for (const [name, unit, change, expected] of cases) {
      const ir = unit.includes("machine") ? "notes.domain" : "notes.feature";
      const { session, result } = await generatedAndroid((call) => (call.label.startsWith(`implement:${ir}/${unit}:`) ? writtenFrom(call, change) : call.label.startsWith("repair:") ? { label: call.label, text: "I give up." } : undefined));
      const outcome = result.irs.find((i) => i.ir === ir)!;
      expect(outcome.status, name).toBe("needs-human");
      expect(outcome.check!.stage, name).toBe("rules");
      expect(outcome.check!.problems.map((p) => p.message).join("\n"), name).toMatch(expected);
      // Nothing of the IR is built while a rule is broken: only the IRs before it were.
      expect(session.tools.ran.filter((r) => r === "build").length, name).toBe(ir === "notes.domain" ? 0 : 2);
    }
  }, 120_000);

  it("allows an import below a module the architecture names, and reads a failed Gradle build and a failed JUnit test", async () => {
    const { session, result } = await generatedAndroid((call) => (call.label.startsWith("implement:notes.feature/screenModel/NoteList:") ? writtenFrom(call, (c) => c.replace("import kotlinx.coroutines.flow.StateFlow", "import kotlinx.coroutines.flow.StateFlow\nimport kotlinx.coroutines.flow.update")) : undefined));
    expect(result.ok).toBe(true);

    session.tools.build = { code: 1, output: "e: file://" + join(session.root, AND, "notes-domain/src/main/kotlin/generated/notes/domain/NoteLifecycle.kt") + ":12:9 Unresolved reference 'made'.\n\nFAILURE: Build failed with an exception." };
    const build = await api.gateRun(session, "G3", "notes.domain@android");
    expect(build.layers[0]!.diagnostics.map((d) => [d.ruleId, d.file, d.message])).toEqual([["g3/build", `${AND}/notes-domain/src/main/kotlin/generated/notes/domain/NoteLifecycle.kt`, "Unresolved reference 'made'."]]);

    session.tools.build = { code: 0, output: "" };
    session.tools.test = { code: 1, output: "ScenarioTests > test_createANote FAILED\n    java.lang.AssertionError: createANote, step 2: state is \"editing\" and the IR says \"saving\"\n\nScenarioTests > test_editANote PASSED\n" };
    const test = await api.gateRun(session, "G3", "notes.feature@android");
    expect(test.layers[0]!.status).toBe("fail");
    expect(test.layers[0]!.diagnostics.map((d) => d.message).join("\n")).toMatch(/createANote, step 2: state is "editing" and the IR says "saving"/);
    expect(rules(test)).toEqual(["g3/test"]);
  }, 60_000);
});
