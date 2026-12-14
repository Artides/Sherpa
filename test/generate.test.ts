import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { parse } from "yaml";
import { linesWith, problemsOf, readingOf, testsOf } from "../src/core/generate/adapter.js";
import { publicNames, regionsOf } from "../src/core/generate/static.js";
import { TemplateError, render } from "../src/core/generate/template.js";
import { frozenSample, writtenFrom } from "./support/code-side.js";
import { edit, freeze, IR } from "./support/stand-in.js";
import { settingsDir } from "../src/core/signing.js";

const GEN = "generated/ios";
const text = (root: string, path: string) => readFileSync(join(root, path), "utf8");
const reading = readingOf({ target: "ios", dir: "packs/ios", manifest: parse(readFileSync("packs/ios/pack.yaml", "utf8")) });
const labels = (session: { provider: { calls: { label: string }[] } }, prefix: string) => session.provider.calls.filter((c) => c.label.startsWith(prefix)).map((c) => c.label);

describe("the template language of a pack", () => {
  it("fills paths, loops with separators and conditions, and leaves no empty line for a block tag", () => {
    const out = render("enum {{name}} {\n{{#each cases}}\n  case {{this.id}}{{#unless @last}} //{{/unless}}\n{{/each}}\n{{#if note}}\n  // {{note}}\n{{else}}\n  // none\n{{/if}}\n}\n({{#each cases sep=\", \"}}{{id}}{{/each}})", { name: "E", cases: [{ id: "a" }, { id: "b" }] });
    expect(out).toBe("enum E {\n  case a //\n  case b\n  // none\n}\n(a, b)");
  });

  it("refuses a value the data does not have, so that a template never writes 'undefined'", () => {
    expect(() => render("{{missing.name}}", {})).toThrow(TemplateError);
    expect(() => render("{{#each list}}x", { list: [] })).toThrow(TemplateError);
  });
});

describe("what the engine reads from the build tools", () => {
  it("finds compiler errors, linter findings and failed assertions, with the file under the generated root", () => {
    const out = ["/r/gen/Sources/A/B.swift:12:5: error: cannot find 'x' in scope", "/r/gen/Sources/A/B.swift:12:5: error: cannot find 'x' in scope", "/r/gen/Sources/A/C.swift:3:1: warning: [Indentation] indent by 2 spaces", "/r/gen/Sources/A/C.swift:9:1: warning: unused variable", "xcodebuild: error: Unable to find a device"].join("\n");
    expect(problemsOf(out, "/r/gen", reading)).toEqual([
      { file: "Sources/A/B.swift", line: 12, message: "cannot find 'x' in scope" },
      { file: "Sources/A/C.swift", line: 3, message: "[Indentation] indent by 2 spaces" },
      { message: "Unable to find a device" },
    ]);
  });

  it("reads which tests ran and passed, and the lines a contract test prints", () => {
    const out = "Test Case '-[M.ScenarioTests test_a]' started.\nTest Case '-[M.ScenarioTests test_a]' passed (0.1 seconds).\nTest Case '-[M.ScenarioTests test_b]' failed (0.1 seconds).\nxx SHERPA-CONTRACT {\"a\":1}";
    expect(testsOf(out, reading)).toEqual([{ name: "test_a", passed: true }, { name: "test_b", passed: false }]);
    expect(linesWith(out, "SHERPA-CONTRACT ")).toEqual(['{"a":1}']);
  });

  it("lists the public declarations of a file and its marked regions", () => {
    expect(publicNames("public struct A {\n  public init() {}\n  public private(set) var b = 1\n  @MainActor public func c() {}\n  func hidden() {}\n}\nextension A {\n  public static let d = 2\n}", reading)).toEqual(["struct A", "init", "var b", "func c", "let d"]);
    const regions = regionsOf("head\n  // sherpa:one\n  a\n// sherpa:two\nb\n");
    expect([...regions.keys()]).toEqual(["one", "two"]);
    expect(regions.get("one")).toContain("a");
  });
});

describe("what the engine reads from Kotlin and Gradle, as the Android pack declares it", () => {
  const kotlin = readingOf({ target: "android", dir: "packs/android", manifest: parse(readFileSync("packs/android/pack.yaml", "utf8")) });

  it("finds compiler errors, ktlint findings, failed assertions and a failed task", () => {
    const out = [
      "e: file:///r/gen/notes-feature/src/main/kotlin/generated/notes/feature/A.kt:12:5 Unresolved reference 'x'.",
      "/r/gen/notes-domain/src/main/kotlin/generated/notes/domain/B.kt:3:1: Unexpected blank line(s) before \"}\" (standard:no-blank-line-before-rbrace)",
      "ScenarioTests > test_a FAILED",
      "    java.lang.AssertionError: a, step 1: state is \"x\" and the IR says \"y\"",
      "    kotlin.NotImplementedError: An operation is not implemented: sherpa: not generated",
      "Execution failed for task ':notes-feature:compileDebugKotlin'.",
      "BUILD FAILED in 3s",
    ].join("\n");
    expect(problemsOf(out, "/r/gen", kotlin)).toEqual([
      { file: "notes-feature/src/main/kotlin/generated/notes/feature/A.kt", line: 12, message: "Unresolved reference 'x'." },
      { file: "notes-domain/src/main/kotlin/generated/notes/domain/B.kt", line: 3, message: 'Unexpected blank line(s) before "}" (standard:no-blank-line-before-rbrace)' },
      { message: 'a, step 1: state is "x" and the IR says "y"' },
      { message: "An operation is not implemented: sherpa: not generated" },
      { message: "Execution failed for task ':notes-feature:compileDebugKotlin'." },
    ]);
  });

  it("reads which JUnit tests ran and passed", () => {
    const out = "> Task :notes-domain:test\n\nDomainTests > test_vectors PASSED\n\ngenerated.notes.feature.ScenarioTests > test_b FAILED\n    java.lang.AssertionError: no\n";
    expect(testsOf(out, kotlin)).toEqual([{ name: "test_vectors", passed: true }, { name: "test_b", passed: false }]);
  });

  it("lists what a Kotlin file declares public, and which packages it imports", () => {
    const source = [
      "package generated.notes.feature",
      "import androidx.lifecycle.ViewModel",
      "import generated.notes.domain.*",
      "import kotlinx.coroutines.flow.MutableStateFlow",
      "import kotlinx.serialization.json.Json as J",
      "public class A(private val x: Int) : ViewModel() {",
      "    public data class B(public val c: Int)",
      "    @Composable public fun d() {}",
      "    public suspend operator fun invoke(): Int = 1",
      "    override val e: Int = 1",
      "    private fun hidden() {}",
      "}",
      "public fun Note.brokenInvariant(): String? = null",
      "public data object F : G",
      "public enum class H(public val id: String) { I(\"i\") }",
      "public sealed interface J<out T>",
    ].join("\n");
    expect(publicNames(source, kotlin)).toEqual(["class A", "class B", "fun d", "fun invoke", "fun brokenInvariant", "object F", "class H", "interface J"]);
    expect([...source.matchAll(kotlin.import)].map((m) => m.groups!["module"])).toEqual(["androidx.lifecycle", "generated.notes.domain", "kotlinx.coroutines.flow", "kotlinx.serialization.json"]);
  });
});

describe("timestamps, durations and bytes in generated code", () => {
  const reminder = (root: string) =>
    edit(root, IR("notes.domain"), (d) => {
      d.types.push({
        id: "Reminder",
        kind: "value",
        title: "Reminder",
        description: "When a note comes back to the user.",
        origin: { type: "decision", ref: "D-002" },
        fields: [
          { id: "at", type: "timestamp", title: "At", description: "The instant of the reminder." },
          { id: "snooze", type: "duration", title: "Snooze", description: "How long a snooze lasts." },
          { id: "token", type: "bytes", title: "Token", description: "What the notification service gave." },
          { id: "history", type: "list<timestamp>", title: "History", description: "When it rang before." },
        ],
        invariants: [
          { id: "snoozeShort", title: "Snooze is short", description: "A snooze lasts at most an hour.", expr: 'reminder.snooze <= duration("1h")' },
          { id: "tokenSmall", title: "Token is small", description: "The token has at most 4 bytes.", expr: "size(reminder.token) <= 4" },
        ],
      });
      d.provides.push({ element: "Reminder", kind: "type" });
    });
  const paths = (root: string, target: string) => api.generatePlan(root, target).units.map((u) => u["path"] as string);

  it("a project that uses none has no runtime for them, and its implementer is not told about them", async () => {
    const session = await frozenSample();
    expect(paths(session.root, "ios").filter((p) => /Runtime|Wire/.test(p))).toEqual([]);
    expect(paths(session.root, "android").filter((p) => /runtime|Wire/.test(p))).toEqual([]);
    await api.generateRun(session, "ios");
    expect(text(session.root, `${GEN}/Package.swift`)).not.toContain("SherpaRuntime");
    expect(session.provider.calls.some((c) => JSON.stringify(c.messages).includes("how this pack writes timestamps"))).toBe(false);
  });

  it("an IR that uses them brings the runtime to its module and to every module that needs it, with the vectors in the wire form", async () => {
    const session = await frozenSample(undefined, reminder);
    const vectors = JSON.parse(text(session.root, ".sherpa/tests/notes.domain/0.1.0/vectors.json"));
    expect(vectors.samples.Reminder).toEqual({ at: "2026-01-02T03:04:05Z", snooze: "90s", token: "AQID", history: [] });
    // One hour and a millisecond to either side of it; four bytes and five.
    const tried = vectors.invariants.filter((v: any) => v.type === "Reminder").map((v: any) => [v.value.snooze, v.value.token, v.broken]);
    expect(tried).toEqual(expect.arrayContaining([["3600s", "AQID", null], ["3600.001s", "AQID", "snoozeShort"], ["90s", "YWFhYWE=", "tokenSmall"]]));

    expect(paths(session.root, "ios").filter((p) => /Runtime|Wire/.test(p)).sort()).toEqual(["Sources/NotesDomain/Wire.swift", "Sources/NotesFeature/Wire.swift", "Sources/NotesNoteStore/Wire.swift", "Sources/SherpaRuntime/Wire.swift"]);
    expect((await api.generateRun(session, "ios")).ok).toBe(true);
    const manifest = text(session.root, `${GEN}/Package.swift`);
    expect(manifest).toContain('.target(name: "SherpaRuntime"),');
    expect(manifest).toContain('.target(name: "NotesDomain", dependencies: ["SherpaRuntime"])');
    expect(manifest).toContain('.target(name: "NotesFeature", dependencies: ["SherpaRuntime", "NotesDomain", "NotesNoteStore"]');
    expect(text(session.root, `${GEN}/Sources/NotesDomain/Reminder.swift`)).toMatch(/public var at: Timestamp\n[^]*public var snooze: TimeSpan\n[^]*public var token: Bytes\n[^]*public var history: \[Timestamp\]/);
    const told = session.provider.calls.filter((c) => JSON.stringify(c.messages).includes("how this pack writes timestamps")).map((c) => c.label.split(":")[1]);
    expect(told).toEqual(expect.arrayContaining(["notes.domain/invariants/Reminder", "notes.feature/useCase/createNote"]));

    expect(paths(session.root, "android").filter((p) => /runtime|Wire/.test(p)).sort()).toEqual(["sherpa-runtime/build.gradle.kts", "sherpa-runtime/src/main/kotlin/generated/sherpa/Wire.kt"]);
    expect((await api.generateRun(session, "android")).ok).toBe(true);
    const AND = "generated/android";
    expect(text(session.root, `${AND}/settings.gradle.kts`)).toContain('include(":sherpa-runtime")');
    expect(text(session.root, `${AND}/notes-domain/build.gradle.kts`)).toContain('api(project(":sherpa-runtime"))');
    expect(text(session.root, `${AND}/notes-domain/src/main/kotlin/generated/notes/domain/Reminder.kt`)).toMatch(/val at: generated\.sherpa\.Timestamp,[^]*val snooze: generated\.sherpa\.TimeSpan,[^]*val token: generated\.sherpa\.Bytes,[^]*val history: List<generated\.sherpa\.Timestamp>,/);
  });
});

describe("sherpa generate", () => {
  it("takes what models wrote in another generated tree, by the hash of its inputs, and leaves out a file that is not what its lock says", async () => {
    const first = await frozenSample();
    expect((await api.generateRun(first, "ios")).ok).toBe(true);
    const from = join(first.root, GEN);
    const edited = "Sources/NotesFeature/CreateNote.swift";
    writeFileSync(join(from, edited), `${text(first.root, `${GEN}/${edited}`)}// by hand\n`);

    const second = await frozenSample();
    expect(api.generateReuse(second.root, from)).toEqual({ taken: 9, skipped: [edited] });
    const result = await api.generateRun(second, "ios");
    expect(result.ok).toBe(true);
    expect(result.irs.flatMap((o) => o.units).filter((u) => u.how === "cache").length).toBe(9);
    expect(labels(second, "implement:").length).toBe(1);
    expect(() => api.generateReuse(second.root, join(second.root, "nowhere"))).toThrow(/has no sherpa.lock.json/);
  });

  it("writes with programs first: templates, data and a stub for every unit a model writes, each under its header and in the lock", async () => {
    const session = await frozenSample();
    const plan = api.generatePlan(session.root, "ios");
    expect(plan.units.every((u) => u["state"] === "missing")).toBe(true);
    expect(plan.units.filter((u) => u["writer"] === "model").length).toBe(10);
    const result = await api.generateRun(session, "ios");
    expect(result.ok).toBe(true);
    expect(text(session.root, `${GEN}/Sources/NotesDomain/Note.swift`).split("\n")[0]).toMatch(/^\/\/ Generated by sherpa\. Do not edit: change the IR\. ir notes\.domain@0\.1\.0 unit type\/Note input [0-9a-f]{12} pack ios@/);
    expect(text(session.root, `${GEN}/Tests/NotesFeatureTests/ScenarioTests.swift`)).toContain("func test_createANote()");
    const lock = JSON.parse(text(session.root, `${GEN}/sherpa.lock.json`));
    expect(lock.files["Sources/NotesFeature/CreateNote.swift"]).toMatchObject({ unit: "notes.feature/useCase/createNote", ir: "notes.feature", version: "0.1.0", writer: "model", model: "claude-haiku-5-5" });
    expect(api.generatePlan(session.root, "ios").units.every((u) => u["state"] === "current")).toBe(true);
  });

  it("gives the implementer one unit per call: its slice of the IR, the stub and the files programs wrote, never the tests", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    const calls = session.provider.calls.filter((c) => c.label.startsWith("implement:"));
    expect(calls.length).toBe(10);
    const call = calls.find((c) => c.label.startsWith("implement:notes.feature/screenModel/NoteEdit:ios:"))!;
    const prompt = call.messages[0]!.content as string;
    expect(prompt).toContain("with:\n              title: title\n              body: body");
    expect(prompt).toContain("Trace: ");
    expect(prompt).not.toContain("ScenarioTests");
    expect(call.model).toBe("claude-haiku-5-5");
  });

  it("the same inputs give the same bytes with no model call: from the files, and from the cache when the files are gone", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    const file = `${GEN}/Sources/NotesFeature/NoteListModel.swift`;
    const before = text(session.root, file);
    const calls = session.provider.calls.length;
    const again = await api.generateRun(session, "ios");
    expect(again.irs.flatMap((i) => i.units.map((u) => u.how))).toEqual(Array(10).fill("current"));
    rmSync(join(session.root, GEN), { recursive: true });
    const third = await api.generateRun(session, "ios");
    expect(third.irs.flatMap((i) => i.units.map((u) => u.how))).toEqual(Array(10).fill("cache"));
    expect(text(session.root, file)).toBe(before);
    expect(session.provider.calls.length).toBe(calls);
  });

  it("a change of the IR regenerates only the units whose slice changed", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    api.irBump(session.root, "notes.feature", "patch");
    edit(session.root, IR("notes.feature"), (d) => (d.useCases[0].description = "Reads the saved notes from the store, newest first as the store returns them."));
    await freeze(session, "notes.feature");
    const before = labels(session, "implement:").length;
    const result = await api.generateRun(session, "ios").catch((e) => { console.log(session.provider.calls.at(-1)!.messages[0]!.content.slice(0, 1500)); throw e; });
    expect(result.ok).toBe(true);
    const feature = result.irs.find((i) => i.ir === "notes.feature")!;
    // The use case itself, and the two state holders, which are shown the signature of every use case.
    expect(feature.units.filter((u) => u.how === "model").map((u) => u.unit).sort()).toEqual(["notes.feature/screenModel/NoteEdit", "notes.feature/screenModel/NoteList", "notes.feature/useCase/listNotes"]);
    expect(labels(session, "implement:").length).toBe(before + 3);
    expect(session.provider.calls.at(-1)!.messages[0]!.content).toContain("previous file");
  });

  it("a model-written file whose inputs changed stands as its stub until it is written again, so the rest of the tree still builds", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    const path = "generated/ios/Sources/NotesFeature/ListNotes.swift";
    const old = readFileSync(join(session.root, path), "utf8");
    expect(old).not.toContain("sherpa: not generated");
    api.irBump(session.root, "notes.feature", "patch");
    edit(session.root, IR("notes.feature"), (d) => (d.useCases[0].description = "Reads the saved notes from the store, newest first as the store returns them."));
    await freeze(session, "notes.feature");
    // The domain alone is generated: the feature's turn has not come, and its code was written against other inputs.
    const result = await api.generateRun(session, "ios", "notes.domain");
    expect(result.ok).toBe(true);
    expect(readFileSync(join(session.root, path), "utf8")).toContain("sherpa: not generated");
    const aside = join(session.root, ".sherpa/cache/previous/ios/Sources/NotesFeature/ListNotes.swift");
    expect(readFileSync(aside, "utf8")).toBe(old);
    // A unit whose inputs did not change keeps its code.
    expect(readFileSync(join(session.root, "generated/ios/Sources/NotesFeature/ArchiveNote.swift"), "utf8")).not.toContain("sherpa: not generated");
    expect(api.driftCheck(session.root, "ios").entries.filter((e) => e.path === path).map((e) => e.state)).toEqual(["stub"]);
    // When its turn comes the implementer starts from what was set aside, and nothing is left aside after.
    await api.generateRun(session, "ios");
    const call = session.provider.calls.filter((c) => c.label.startsWith("implement:notes.feature/useCase/listNotes")).at(-1)!;
    expect(call.messages[0]!.content).toContain("previous file");
    expect(existsSync(aside)).toBe(false);
    expect(api.driftCheck(session.root, "ios").entries).toEqual([]);
  });

  it("minimal-diff mode flags a change outside the region of the element that changed", async () => {
    let second = false;
    const session = await frozenSample((call) => (second && call.label.startsWith("implement:notes.domain/machine/") ? writtenFrom(call, (c) => c.replace('let _ = "putAway"', 'let _ = "rewritten for no reason"')) : undefined));
    await api.generateRun(session, "ios", "notes.domain");
    second = true;
    api.irBump(session.root, "notes.domain", "patch");
    edit(session.root, IR("notes.domain"), (d) => (d.stateMachines[0].transitions[0].description = "A draft is stored for the first time."));
    await freeze(session, "notes.domain");
    const result = await api.generateRun(session, "ios", "notes.domain");
    expect(result.irs[0]!.outside).toEqual([{ unit: "notes.domain/machine/NoteLifecycle", region: "putAway" }]);
  });

  it("refuses a file that breaks what a program can check, before any build: placeholder, forbidden import, undeclared public symbol, missing trace", async () => {
    const cases: [string, (c: string) => string, RegExp][] = [
      ["placeholder", (c) => `${c}// TODO later\n`, /IOS-1/],
      ["import", (c) => c.replace("import Foundation", "import Foundation\nimport UIKit"), /architecture: a useCase unit may not import UIKit/],
      ["origin", (c) => `${c}public func helper() {}\n`, /origin: the public declaration "func helper" is not in the stub/],
      ["contract", (c) => c.replace("public init(", "init("), /contract: the public declaration "init" of the stub is missing/],
      ["trace", (c) => c.replace(/\/\/ sherpa:\w+\n/, ""), /trace: the comment "\/\/ sherpa:\w+" must mark/],
    ];
    for (const [name, change, message] of cases) {
      const session = await frozenSample((call) => (call.label.startsWith("implement:notes.feature/useCase/createNote:") ? writtenFrom(call, change) : call.label.startsWith("repair:") ? { label: call.label, text: "I give up." } : undefined));
      const result = await api.generateRun(session, "ios");
      const feature = result.irs.find((i) => i.ir === "notes.feature")!;
      expect(feature.status, name).toBe("needs-human");
      expect(feature.check!.stage, name).toBe("rules");
      expect(feature.check!.problems.map((p) => p.message).join("\n"), name).toMatch(message);
      expect(session.tools.ran.filter((r) => r === "build").length, name).toBe(2); // the builds of the domain and of the port only
    }
  }, 180_000); // five generation runs: about a minute on an idle machine

  it("the write tool takes only the unit files of the IR: tests, files of programs, native code and paths outside are refused", async () => {
    const refused: string[] = [];
    let turn = 0;
    const session = await frozenSample((call) => {
      if (call.label.startsWith("implement:notes.feature/useCase/createNote:")) return writtenFrom(call, (c) => `${c}// TODO\n`);
      if (!call.label.startsWith("repair:")) return undefined;
      const last = call.messages.at(-1)!.content;
      if (Array.isArray(last)) for (const block of last) if (block.type === "tool_result") refused.push(block.content);
      const tries = ["Tests/NotesFeatureTests/ScenarioTests.swift", "Sources/NotesFeature/NotesFeatureError.swift", "../../native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift", "../../.sherpa/ir/notes.feature.yaml", "Sources/NotesDomain/NoteLifecycle.swift"];
      const path = tries[turn++];
      return path ? { label: call.label, toolCalls: [{ name: "write_unit", input: { path, content: "hacked" } }] } : { label: call.label, text: "done" };
    });
    const tests = () => text(session.root, `${GEN}/Tests/NotesFeatureTests/ScenarioTests.swift`);
    const result = await api.generateRun(session, "ios");
    expect(result.ok).toBe(false);
    expect(refused.filter((r) => /refused: you may write only|is outside generated\/ios/.test(r)).length).toBe(5);
    expect(tests()).not.toContain("hacked");
    expect(text(session.root, "native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift")).not.toContain("hacked");
    expect(text(session.root, `${GEN}/Sources/NotesDomain/NoteLifecycle.swift`)).not.toContain("hacked");
  });

  it("repairs through the tools: the implementer reads the failure, rewrites its unit and asks for a check", async () => {
    const session = await frozenSample((call) => {
      if (call.label.startsWith("implement:notes.domain/machine/")) return writtenFrom(call, (c) => `${c}// FIXME\n`);
      if (!call.label.startsWith("repair:")) return undefined;
      const said = JSON.stringify(call.messages);
      if (said.includes("Everything passes")) return { label: call.label, text: "done" };
      if (said.includes("written: ")) return { label: call.label, toolCalls: [{ name: "check", input: {} }] };
      const file = text(session.root, `${GEN}/Sources/NotesDomain/NoteLifecycle.swift`);
      return { label: call.label, toolCalls: [{ name: "write_unit", input: { path: "generated/ios/Sources/NotesDomain/NoteLifecycle.swift", content: file.replace("// FIXME\n", "") } }] };
    });
    const result = await api.generateRun(session, "ios", "notes.domain");
    expect(result.irs[0]).toMatchObject({ status: "done", attempts: [{ role: "implementer", checks: 0 }] });
    expect(result.irs[0]!.units.find((u) => u.unit === "notes.domain/machine/NoteLifecycle")!.how).toBe("repair");
    expect(session.provider.calls.find((c) => c.label.startsWith("repair:"))!.messages[0]!.content).toContain("IOS-1");
    expect(text(session.root, `${GEN}/Sources/NotesDomain/NoteLifecycle.swift`)).not.toContain("FIXME");
  });

  it("three failed checks by the implementer, two by the escalation implementer, then a person: nothing is recorded as generated", async () => {
    const session = await frozenSample((call) => (call.label.startsWith("repair:") ? { label: call.label, toolCalls: [{ name: "check", input: {} }] } : undefined));
    session.tools.build = { code: 65, output: `${join(session.root, GEN)}/Sources/NotesDomain/NoteLifecycle.swift:9:3: error: cannot find 'made' in scope` };
    const result = await api.generateRun(session, "ios");
    expect(result.ok).toBe(false);
    expect(result.irs[0]).toMatchObject({ ir: "notes.domain", status: "needs-human", attempts: [{ role: "implementer", checks: 3 }, { role: "escalationImplementer", checks: 2 }] });
    expect(result.irs[0]!.check).toMatchObject({ stage: "build", problems: [{ file: "Sources/NotesDomain/NoteLifecycle.swift", line: 9 }] });
    const repairs = session.provider.calls.filter((c) => c.label.startsWith("repair:"));
    expect(new Set(repairs.map((c) => c.model))).toEqual(new Set(["claude-haiku-5-5", "claude-sonnet-5-5"]));
    // What needs the domain waits; the port does not need a model and does not depend on the failure.
    expect(result.irs.map((i) => [i.ir, i.status])).toEqual([["notes.domain", "needs-human"], ["notes.note-store", "skipped"], ["notes.feature", "skipped"]]);
    expect(JSON.parse(text(session.root, `${GEN}/sherpa.lock.json`)).files["Sources/NotesDomain/NoteLifecycle.swift"].model).toBeUndefined();
    expect(api.generatePlan(session.root, "ios").units.find((u) => u["path"] === "Sources/NotesDomain/NoteLifecycle.swift")!["state"]).not.toBe("current");
  });

  it("a build that fails only in files no model of the IR writes goes to a person, with no attempt spent", async () => {
    const session = await frozenSample((call) => (call.label.startsWith("repair:") ? { label: call.label, toolCalls: [{ name: "check", input: {} }] } : undefined));
    session.tools.build = { code: 65, output: `${join(session.root, GEN)}/Package.swift:3:1: error: the tools version is not supported` };
    const result = await api.generateRun(session, "ios", "notes.domain");
    expect(result.irs[0]).toMatchObject({ ir: "notes.domain", status: "needs-human", attempts: [], triage: { stage: "build", files: ["Package.swift"] } });
    expect(session.provider.calls.filter((c) => c.label.startsWith("repair:"))).toEqual([]);
    expect(api.metrics(session.root).generation).toMatchObject({ ios: { needsHuman: 1 } });
  });

  it("a failing test counts as a failed check, and the implementer cannot change the test: it reports a defect and a person decides", async () => {
    const session = await frozenSample((call) => (call.label.startsWith("repair:") ? { label: call.label, toolCalls: [{ name: "report_test_defect", input: { test: "test_createANote", reason: "The test expects a title the IR does not give." } }] } : undefined));
    session.tools.test = { code: 65, output: `Test Case '-[NotesDomainTests.DomainTests test_invariants]' failed (0.1 seconds).\n${join(session.root, GEN)}/Tests/NotesDomainTests/DomainTests.swift:20: error: -[NotesDomainTests.DomainTests test_invariants] : XCTAssertEqual failed` };
    const result = await api.generateRun(session, "ios", "notes.domain");
    expect(result.irs[0]).toMatchObject({ status: "test-defect", defect: { test: "test_createANote" }, check: { stage: "test" } });
  });

  it("a spec gap stops the IR instead of a guess, at the first writing or during repair", async () => {
    const first = await frozenSample((call) => (call.label.startsWith("implement:notes.feature/useCase/editNote:") ? { label: call.label, output: { content: "", gapElement: "editNote", gap: "What happens to an archived note?" } } : undefined));
    const result = await api.generateRun(first, "ios");
    expect(result.irs.find((i) => i.ir === "notes.feature")).toMatchObject({ status: "gap", gap: { element: "editNote", question: "What happens to an archived note?" } });
    expect(text(first.root, `${GEN}/Sources/NotesFeature/EditNote.swift`)).toContain("sherpa: not generated");

    const second = await frozenSample((call) => {
      if (call.label.startsWith("implement:notes.domain/machine/")) return writtenFrom(call, (c) => `${c}// TODO\n`);
      return call.label.startsWith("repair:") ? { label: call.label, toolCalls: [{ name: "report_spec_gap", input: { element: "putAway", question: "May a draft be archived?" } }] } : undefined;
    });
    expect((await api.generateRun(second, "ios", "notes.domain")).irs[0]).toMatchObject({ status: "gap", gap: { element: "putAway" } });
  });

  it("generates only from frozen IR files", async () => {
    const session = await frozenSample();
    await expect(api.generateRun(session, "ios", "notes.app")).rejects.toThrow(/not a frozen IR the pack ios generates/);
  });

  it("needs the simulator, a machine setting, and says how to set it (0141)", async () => {
    const session = await frozenSample();
    const machine = join(settingsDir(), "machine.yaml");
    const before = readFileSync(machine, "utf8");
    writeFileSync(machine, before.replace(/^ios:\n  destination: .*\n/m, ""));
    try {
      await expect(api.generateRun(session, "ios", "notes.domain")).rejects.toThrow(/needs \{destination\}; set it with sherpa target link ios --set destination=<value> or SHERPA_IOS_DESTINATION/);
    } finally {
      writeFileSync(machine, before);
    }
  });

  it("refuses a machine value in the configuration: settings/out-of-scope (0141)", async () => {
    const session = await frozenSample();
    edit(session.root, ".sherpa/config.yaml", (d) => (d.adapters = { ios: { destination: "platform=iOS Simulator,name=mine" } }));
    await expect(api.generateRun(session, "ios", "notes.domain")).rejects.toThrow(/settings\/out-of-scope: adapters\.ios\.destination is a machine value/);
    edit(session.root, ".sherpa/config.yaml", (d) => {
      delete d.adapters;
      d.settings = { ios: { destination: "platform=iOS Simulator,name=mine" } };
    });
    await expect(api.generateRun(session, "ios", "notes.domain")).rejects.toThrow(/settings\/out-of-scope: settings\.ios\.destination is a machine value/);
  });

  it("removes the files of units that no longer exist", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    const lockPath = join(session.root, GEN, "sherpa.lock.json");
    const lock = JSON.parse(readFileSync(lockPath, "utf8"));
    lock.files["Sources/NotesFeature/Gone.swift"] = { ...lock.files["Sources/NotesFeature/ListNotes.swift"], unit: "notes.feature/useCase/gone" };
    writeFileSync(lockPath, JSON.stringify(lock));
    writeFileSync(join(session.root, GEN, "Sources/NotesFeature/Gone.swift"), "// old");
    const result = await api.generateRun(session, "ios");
    expect(result.removed).toEqual(["Sources/NotesFeature/Gone.swift"]);
    expect(existsSync(join(session.root, GEN, "Sources/NotesFeature/Gone.swift"))).toBe(false);
  });
});

describe("sherpa pack install", () => {
  it("copies the engine's pack into the project, and does not replace the project's own without --force", async () => {
    const session = await frozenSample();
    expect(() => api.packInstall(session.root, "ios")).toThrow(/it is the project's own/);
    writeFileSync(join(session.root, ".sherpa/packs/ios/pack.yaml"), "changed");
    expect(api.packInstall(session.root, "ios", true).files).toBeGreaterThan(20);
    expect(text(session.root, ".sherpa/packs/ios/pack.yaml")).toBe(readFileSync("packs/ios/pack.yaml", "utf8"));
    expect(() => api.packInstall(session.root, "windows")).toThrow(/the engine has no pack for windows; it has: android, ios/);
  });

  it("the pack of the sample is the engine's pack", () => {
    const list = (dir: string): string[] => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? list(join(dir, e.name)).map((n) => `${e.name}/${n}`) : [e.name])).sort();
    for (const target of ["ios", "android"]) {
      expect(list(`examples/notes/.sherpa/packs/${target}`)).toEqual(list(`packs/${target}`));
      for (const name of list(`packs/${target}`)) expect(readFileSync(join("examples/notes/.sherpa/packs", target, name), "utf8"), name).toBe(readFileSync(join("packs", target, name), "utf8"));
    }
  });
});
