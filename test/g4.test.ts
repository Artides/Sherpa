import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { frozenSample } from "./support/code-side.js";
import { edit, freeze, IR } from "./support/stand-in.js";
import { approveAs } from "./support/signers.js";

const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }, layer: number) => result.layers[layer - 1]?.diagnostics.map((d) => d.ruleId) ?? [];
const layers = (result: { layers: { name: string; status: string }[] }) => result.layers.map((l) => [l.name, l.status]);

/** The sample frozen up to its composition and generated for both targets, with stand-ins for the models and the build tools. */
async function app(change?: (root: string) => void) {
  const session = await frozenSample(undefined, change);
  await freeze(session, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(session, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  return session;
}

describe("generating from a composition", () => {
  it("writes a composition root and end-to-end tests that reach every feature through it, on both targets", async () => {
    const session = await app();
    const swift = readFileSync(join(session.root, "generated/ios/Sources/NotesApp/NotesAppRoot.swift"), "utf8");
    expect(swift).toContain("public init(store: any NoteStore)");
    expect(swift).toContain("NotesFeatureFlow(store: store)");
    const kotlin = readFileSync(join(session.root, "generated/android/notes-app/src/main/kotlin/generated/notes/app/NotesAppRoot.kt"), "utf8");
    expect(kotlin).toContain("public fun makeNotesFlow(): NotesFeatureFlow = NotesFeatureFlow(store = store)");
    const e2e = readFileSync(join(session.root, "generated/ios/Tests/NotesAppTests/EndToEndNotesTests.swift"), "utf8");
    expect(e2e).toContain("NotesAppRoot(store: store).makeNotesFlow()");
    expect(e2e).toContain('"suite": "e2e:notes"');
    // The vectors of the feature, byte for byte, beside the tests of the app.
    expect(readFileSync(join(session.root, "generated/ios/Tests/NotesAppTests/vectors-notes.json"), "utf8")).toBe(readFileSync(join(session.root, "generated/ios/Tests/NotesFeatureTests/vectors.json"), "utf8"));
    expect(readFileSync(join(session.root, "generated/ios/Package.swift"), "utf8")).toContain('.target(name: "NotesApp", dependencies: ["NotesDomain", "NotesNoteStore", "NotesFeature"])');
    expect(readFileSync(join(session.root, "generated/android/settings.gradle.kts"), "utf8")).toContain('include(":notes-app")');
  });
});

describe("G2 on a composition", () => {
  it("is not probed where the pack writes its code with programs alone: no implementer reads it", async () => {
    const session = await frozenSample();
    const result = await api.gateRun(session, "G2", "notes.app");
    expect([result.layers[2]!.name, result.layers[2]!.status]).toEqual(["implementer-proxy probe", "pass"]);
    expect(result.layers[2]!.diagnostics.map((d) => [d.ruleId, d.severity])).toEqual([["probe/programs", "information"], ["probe/programs", "information"]]);
    expect(result.layers[2]!.diagnostics[0]!.message).toMatch(/the pack of ios writes the code of a composition with programs alone \(3 unit\(s\), none by a model\)/);
    expect(session.provider.calls.filter((c) => c.label.startsWith("g2.probe:notes.app:"))).toEqual([]);
    // A pack that gives a unit of the composition to a model gets the probe back, for that target.
    const pack = join(session.root, ".sherpa/packs/ios/pack.yaml");
    const before = readFileSync(pack, "utf8");
    const after = before.replace(/(- \{id: root, kind: composition, [^\n]*?)writer: template, template: /, "$1writer: model, stub: ");
    expect(after).not.toBe(before);
    writeFileSync(pack, after);
    await api.gateRun(session, "G2", "notes.app");
    const probes = session.provider.calls.filter((c) => c.label.startsWith("g2.probe:notes.app:"));
    expect(probes.map((c) => c.label)).toEqual(["g2.probe:notes.app:ios:1", "g2.probe:notes.app:ios:2"]);
    expect(probes[0]!.messages.map((m) => (typeof m.content === "string" ? m.content : "")).join("\n")).toMatch(/no scenarios of its own, so there is nothing to work out/);
  });
});

describe("G4, the gate of an app", () => {
  it("passes drift, integrated build and parity on both targets, and waits for the approvals of G3", async () => {
    const session = await app();
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "pass"], ["integrated", "pass"], ["parity", "pass"], ["pipeline", "needs-human"]]);
    expect(gate.status).toBe("needs-human");
    const packet = gate.packet as any;
    expect(packet.complete).toBe(false);
    expect(packet.targets.ios).toMatchObject({ drift: 0, build: "pass" });
    expect(packet.targets.android).toMatchObject({ drift: 0, build: "pass" });
    expect(packet.targets.ios.observations).toBe(packet.targets.android.observations);
    expect(packet.targets.ios.g3.open).toEqual(["notes.domain@ios", "notes.note-store@ios", "notes.feature@ios", "notes.app@ios"]);
    const report = parse(readFileSync(join(session.root, ".sherpa/reports/parity-notes.app.yaml"), "utf8"));
    expect(report.compared).toBe(packet.parity.compared);
    expect(report.compared).toBeGreaterThan(50);
    expect(report.differences).toEqual([]);
  });

  it("is complete once a person approved the code of every IR on every target at G3", async () => {
    const session = await app();
    for (const target of ["ios", "android"]) {
      for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) {
        const { approval } = await approveAs(session, "G3", `${ir}@${target}`);
        expect(approval, `${ir}@${target}`).toBeDefined();
      }
    }
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(gate.status).toBe("pass");
    expect((gate.packet as any).complete).toBe(true);
    // An approval is of the code that was reviewed: after a regeneration with other bytes it no longer counts.
    const lock = join(session.root, "generated/ios/sherpa.lock.json");
    const path = join(session.root, "generated/ios/Sources/NotesFeature/CreateNote.swift");
    writeFileSync(path, `${readFileSync(path, "utf8")}\n// other bytes`);
    const data = JSON.parse(readFileSync(lock, "utf8"));
    const { createHash } = await import("node:crypto");
    // The lock keeps the hash of the body, without the header line.
    const body = readFileSync(path, "utf8").split("\n").filter((line) => !line.includes("Generated by sherpa")).join("\n");
    data.files["Sources/NotesFeature/CreateNote.swift"].content = `sha256:${createHash("sha256").update(body).digest("hex")}`;
    writeFileSync(lock, JSON.stringify(data, null, 2));
    const again = await api.gateRun(session, "G4", "notes.app");
    expect(again.status).toBe("needs-human");
    expect((again.packet as any).targets.ios.g3.open).toEqual(["notes.feature@ios"]);
  });

  it("refuses an IR that is no frozen composition", async () => {
    const session = await frozenSample();
    expect(rules(await api.gateRun(session, "G4", "notes.feature"), 1)).toEqual(["g4/composition"]);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(gate.status).toBe("fail");
    expect(gate.layers[0]!.diagnostics[0]!.message).toMatch(/not frozen/);
    expect(rules(await api.gateRun(session, "G4", "nothing"), 1)).toEqual(["g4/composition"]);
  });

  it("layer 1 fails on a hand edit in generated code, on a file nobody generated and on a file that is gone, before any tool runs", async () => {
    const session = await app();
    const ran = session.tools.ran.length;
    const edited = join(session.root, "generated/android/notes-feature/src/main/kotlin/generated/notes/feature/Flow.kt");
    writeFileSync(edited, `${readFileSync(edited, "utf8")}\n// tuned by hand\n`);
    writeFileSync(join(session.root, "generated/ios/Sources/NotesFeature/Helper.swift"), "// mine\n");
    rmSync(join(session.root, "generated/ios/Sources/NotesDomain/Note.swift"));
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(gate.status).toBe("fail");
    expect(layers(gate)).toEqual([["drift", "fail"]]);
    expect(gate.layers[0]!.diagnostics.map((d) => [d.file, d.ruleId])).toEqual([
      ["generated/ios/Sources/NotesDomain/Note.swift", "g4/drift"],
      ["generated/ios/Sources/NotesFeature/Helper.swift", "g4/drift"],
      ["generated/android/notes-feature/src/main/kotlin/generated/notes/feature/Flow.kt", "g4/drift"],
    ]);
    expect(session.tools.ran.length).toBe(ran);
    expect((gate.packet as any).targets).toMatchObject({ ios: { drift: 2 }, android: { drift: 1 } });
  });

  it("layer 1 fails on a stored oracle edited by hand, or computed by another oracle version, of the app or of an IR below it", async () => {
    const session = await app();
    const walks = join(session.root, ".sherpa/tests/notes.feature/0.1.0/walks.json");
    const data = JSON.parse(readFileSync(walks, "utf8"));
    data.walks[0].records[0].screen = "Elsewhere";
    writeFileSync(walks, `${JSON.stringify(data, null, 2)}\n`);
    const edited = await api.gateRun(session, "G4", "notes.app");
    expect(layers(edited)).toEqual([["drift", "fail"]]);
    // The tests generated from the stored walks are out of date too: the oracle is what failed.
    expect(rules(edited, 1)).toContain("oracle/edited");
    api.oracleWrite(session.root, "notes.feature", "walks");
    const vectors = join(session.root, ".sherpa/tests/notes.app/0.1.0/vectors.json");
    writeFileSync(vectors, readFileSync(vectors, "utf8").replace(/"oracle": "[^"]+"/, '"oracle": "0.9.0"'));
    const version = rules(await api.gateRun(session, "G4", "notes.app"), 1);
    expect(version).toContain("oracle/version");
    expect(version).not.toContain("oracle/edited");
  });

  it("layer 1 tells a changed input from drift: code generated from other inputs waits for sherpa generate", async () => {
    const session = await app();
    const pack = join(session.root, ".sherpa/packs/ios/templates/Errors.swift.tpl");
    writeFileSync(pack, `${readFileSync(pack, "utf8")}\n// a new line of the template\n`);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(new Set(rules(gate, 1))).toEqual(new Set(["g4/stale"]));
    expect(api.driftCheck(session.root).entries.every((e) => e.state === "stale" && !e.restorable)).toBe(true);
  });

  it("layer 2 fails when one target does not build or a test fails, and says which target", async () => {
    const session = await app();
    const exec = session.tools.exec;
    session.exec = async (program, args, options) => {
      const result = await exec(program, args, options);
      return program === "/usr/bin/env" && args.some((a) => a === ":notes-feature:sherpaTest") ? { code: 1, output: "ScenarioTests > test_editANote FAILED\n    java.lang.AssertionError: editANote, step 3: state is saving and the IR says closed\n", timedOut: false } : result;
    };
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "pass"], ["integrated", "fail"]]);
    expect(gate.layers[1]!.diagnostics.every((d) => d.ruleId === "g4/test" && d.message.startsWith("notes.feature on android"))).toBe(true);
    expect((gate.packet as any).targets).toMatchObject({ ios: { build: "pass" }, android: { build: "fail" } });
    expect((gate.packet as any).complete).toBe(false);
  });

  it("layer 2 fails when a scenario of a feature did not run through the composition root", async () => {
    const session = await app();
    const exec = session.tools.exec;
    session.exec = async (program, args, options) => {
      const result = await exec(program, args, options);
      return args.some((a) => a === "-only-testing:NotesAppTests") ? { ...result, output: result.output.split("\n").filter((l) => !l.includes("test_archiveFails]")).join("\n") } : result;
    };
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(rules(gate, 2)).toEqual(["g4/end-to-end"]);
    expect(gate.layers[1]!.diagnostics[0]!.message).toMatch(/archiveFails of notes.feature did not run through the composition root on ios/);
  });

  it("layer 3 fails when the targets observe a step differently, and names the step and the value on each", async () => {
    const session = await app();
    session.tools.observed = (target, line) => (target === "android" && line.scenario === "blankTitleIsRejected" && line.observed.viewState.failure === "ValidationFailed" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "" } } } : line);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "pass"], ["integrated", "pass"], ["parity", "fail"]]);
    const messages = gate.layers[2]!.diagnostics.map((d) => d.message);
    expect(messages.length).toBeGreaterThanOrEqual(2);
    expect(messages[0]).toMatch(/^e2e:notes, scenario blankTitleIsRejected, step \d+: viewState.failure is "ValidationFailed" on ios and "" on android, and no variance declares the difference$/);
    expect(messages.at(-1)).toMatch(/^notes.feature, scenario blankTitleIsRejected/);
    expect(messages.every((m) => m.includes("blankTitleIsRejected"))).toBe(true);
  });

  it("layer 3 fails when one target observed nothing at a step the other observed", async () => {
    const session = await app();
    session.tools.observed = (target, line) => (target === "ios" && line.suite === "notes.feature" && line.scenario === "editANote" && line.step === 0 ? undefined : line);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(rules(gate, 3)).toEqual(["g4/parity"]);
    expect(gate.layers[2]!.diagnostics[0]!.message).toBe("notes.feature, scenario editANote, step 0: ios observed nothing where android did");
  });

  it("layer 3 allows a difference only where a variance of the IR declares it, and says when a variance is not needed", async () => {
    const variance = (root: string) =>
      edit(root, IR("notes.feature"), (data) => {
        data.variances = [
          {
            id: "androidKeepsNoBlankNotice",
            title: "Blank title notice",
            description: "One target clears the validation failure as the keyboard commits the text.",
            origin: { type: "decision", ref: "D-006" },
            element: "failure",
            targets: { ios: "keeps the failure until the title changes", android: "clears it at once" },
            reason: "The text field of that target reports the change before the save.",
          },
        ];
      });
    const session = await app(variance);
    const plainGate = await api.gateRun(session, "G4", "notes.app");
    expect(plainGate.layers[2]).toMatchObject({ status: "pass" });
    expect(plainGate.layers[2]!.diagnostics.map((d) => [d.ruleId, d.severity])).toEqual([["g4/variance-unused", "warning"]]);
    session.tools.observed = (target, line) => (target === "android" && line.scenario === "blankTitleIsRejected" && line.observed.viewState.failure === "ValidationFailed" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "" } } } : line);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(gate.layers[2]).toMatchObject({ status: "pass", diagnostics: [] });
    const report = parse(readFileSync(join(session.root, ".sherpa/reports/parity-notes.app.yaml"), "utf8"));
    expect(report.declared.length).toBeGreaterThanOrEqual(2);
    expect(report.declared.every((d: any) => d.variance === "androidKeepsNoBlankNotice" && d.path === "viewState.failure")).toBe(true);
    // The variance covers the element it names and nothing else.
    session.tools.observed = (target, line) => (target === "android" && line.scenario === "editANote" && line.step === 0 ? { ...line, observed: { ...line.observed, state: "loading" } } : line);
    expect(new Set(rules(await api.gateRun(session, "G4", "notes.app"), 3))).toEqual(new Set(["g4/parity", "g4/variance-unused"]));
  });
});

describe("drift outside the gate", () => {
  it("says what drifted, puts back what programs wrote and what the cache still holds, and leaves the rest to a person", async () => {
    const session = await app();
    expect(api.driftCheck(session.root).entries).toEqual([]);
    const template = join(session.root, "generated/ios/Sources/NotesFeature/Strings.swift");
    const original = readFileSync(template, "utf8");
    writeFileSync(template, `${original}\n// a note`);
    const model = join(session.root, "generated/android/notes-feature/src/main/kotlin/generated/notes/feature/CreateNote.kt");
    const written = readFileSync(model, "utf8");
    writeFileSync(model, written.replace("made()", "made() // tuned"));
    rmSync(join(session.root, "generated/ios/Tests/NotesFeatureTests/vectors.json"));
    writeFileSync(join(session.root, "generated/android/notes-feature/Extra.kt"), "// mine\n");
    const entries = api.driftCheck(session.root).entries;
    expect(entries.map((e) => [e.target, e.state, e.restorable])).toEqual([["android", "edited", true], ["android", "unknown", false], ["ios", "edited", true], ["ios", "missing", true]]);
    expect(api.driftCheck(session.root, "ios").entries.length).toBe(2);
    const { restored, left } = api.driftRestore(session.root);
    expect(restored.length).toBe(3);
    expect(left.map((e) => e.path)).toEqual(["generated/android/notes-feature/Extra.kt"]);
    expect(readFileSync(template, "utf8")).toBe(original);
    expect(readFileSync(model, "utf8")).toBe(written);
    // Without the cache a file a model wrote cannot be put back by a program: git has it.
    writeFileSync(model, written.replace("made()", "made() // tuned"));
    rmSync(join(session.root, ".sherpa/cache"), { recursive: true });
    expect(api.driftCheck(session.root, "android").entries.find((e) => e.state === "edited")).toMatchObject({ restorable: false });
    expect(api.driftRestore(session.root, "android").restored).toEqual([]);
  });

  it("the build output of a tool is no drift", async () => {
    const session = await app();
    for (const dir of ["generated/android/notes-feature/build/tmp", "generated/android/.gradle", "generated/ios/.build/debug"]) {
      mkdirSync(join(session.root, dir), { recursive: true });
      writeFileSync(join(session.root, dir, "out.bin"), "x");
    }
    expect(api.driftCheck(session.root).entries).toEqual([]);
  });

  it("a pre-commit hook refuses a commit while generated code is edited by hand, and lets it through once restored", async () => {
    const session = await app();
    const git = (...args: string[]) => execFileSync("git", args, { cwd: session.root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    git("init", "-q");
    git("config", "user.email", "dev@example.com");
    git("config", "user.name", "Sample Developer");
    const cli = join(process.cwd(), "src/cli/main.ts");
    const { path } = api.hookInstall(session.root, `"${process.execPath}" --import "file://${join(process.cwd(), "node_modules/tsx/dist/esm/index.mjs")}" "${cli}"`);
    expect(readFileSync(path, "utf8")).toContain("sherpa: generated code is not edited by hand");
    writeFileSync(join(session.root, ".gitignore"), ".sherpa/cache\n.sherpa/runs\n");
    git("add", "-A");
    git("commit", "-q", "-m", "generated");
    const file = join(session.root, "generated/ios/Sources/NotesFeature/Flow.swift");
    const original = readFileSync(file, "utf8");
    writeFileSync(file, `${original}\n// tuned by hand\n`);
    git("add", "-A");
    let refused = "";
    try {
      git("commit", "-q", "-m", "a hand edit");
    } catch (error) {
      refused = `${(error as any).stdout}${(error as any).stderr}`;
    }
    expect(refused).toMatch(/edited\s+generated\/ios\/Sources\/NotesFeature\/Flow.swift/);
    expect(git("log", "--oneline").trim().split("\n").length).toBe(1);
    expect(api.driftRestore(session.root).restored).toEqual(["generated/ios/Sources/NotesFeature/Flow.swift"]);
    writeFileSync(join(session.root, "NOTES.md"), "a change outside generated code\n");
    git("add", "-A");
    git("commit", "-q", "-m", "docs");
    expect(git("log", "--oneline").trim().split("\n").length).toBe(2);
    // A hook someone else wrote is left alone.
    writeFileSync(path, "#!/bin/sh\nexit 0\n");
    expect(() => api.hookInstall(session.root)).toThrow(/sherpa did not write it/);
    expect(existsSync(path)).toBe(true);
  }, 120_000);
});

describe("what the engine says about a project", () => {
  it("a file that was never generated waits for generate: it is not gone, and it blocks no commit", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    // The composition is frozen after the code of the rest was generated: its files were never written.
    await freeze(session, "notes.app");
    const drift = api.driftCheck(session.root, "ios");
    const waiting = drift.entries.filter((e: any) => e.path.includes("NotesApp"));
    expect(waiting.length).toBeGreaterThan(1);
    expect(waiting.every((e: any) => e.state === "stale" && !e.restorable && /not generated yet/.test(e.message))).toBe(true);
    expect(drift.ok).toBe(true);
  });

  it("status says, target by target, what is written, what drifted and what a person approved, and the last G4 of a composition", async () => {
    const session = await app();
    let status = api.status(session.root) as any;
    expect(Object.keys(status.targets).sort()).toEqual(["android", "ios"]);
    expect(status.targets.ios).toMatchObject({ states: { current: status.targets.ios.units.total }, drift: 0, g3: { "notes.domain": null, "notes.app": null } });
    expect(status.g4).toEqual({ "notes.app": null });
    await approveAs(session, "G3", "notes.domain@ios");
    await api.gateRun(session, "G4", "notes.app");
    writeFileSync(join(session.root, "generated/android/notes-domain/src/main/kotlin/generated/notes/domain/Note.kt"), "// by hand\n");
    status = api.status(session.root) as any;
    expect(status.targets.ios.g3["notes.domain"]).toMatch(/^G3-notes.domain@ios-/);
    expect(status.targets.android.g3["notes.domain"]).toBeNull();
    expect(status.targets.android.drift).toBe(1);
    expect(status.g4["notes.app"]).toMatchObject({ status: "needs-human" });
  });

  it("metrics add up the run log: cost by role, model and gate, first-pass and test rates of generation, and what each gate decided", async () => {
    const session = await app();
    await api.gateRun(session, "G4", "notes.app");
    const m = api.metrics(session.root) as any;
    expect(m.total.calls).toBeGreaterThan(40);
    expect(Object.keys(m.byRole).sort()).toEqual(expect.arrayContaining(["implementer", "implementerProxy", "verifier"]));
    expect(m.byRole.implementer.calls).toBe(20);
    const sum = (group: Record<string, { costUsd: number }>) => Object.values(group).reduce((n, g) => n + g.costUsd, 0);
    expect(sum(m.byRole)).toBeCloseTo(m.total.costUsd, 5);
    expect(sum(m.byModel)).toBeCloseTo(m.total.costUsd, 5);
    expect(m.generation.ios).toMatchObject({ firstPassRate: 1, testPassRate: 1 });
    expect(m.generation.android).toMatchObject({ firstPassRate: 1, testPassRate: 1 });
    expect(m.gates.G4).toEqual({ "needs-human": 1 });
    expect(m.gates.G2.pass).toBeGreaterThan(3);
    expect(m.irs.map((i: any) => i.ir ?? i.id).sort()).toEqual(["notes.app", "notes.domain", "notes.feature", "notes.note-store"]);
    expect(m.targets.ios.writtenBy).toEqual({ "claude-haiku-5-5": 10 });
    // Durations of gates and generation, the wait for people (here none: the test clock stands still), what people did.
    expect(m.durations.G2.runs).toBeGreaterThan(3);
    expect(m.durations["generate:ios"].runs).toBe(4);
    expect(m.leadTime.count).toBeGreaterThan(3);
    expect(m.leadTime.medianMs).toBe(0);
    expect(m.people.decisions).toBeGreaterThanOrEqual(m.leadTime.count);
    expect(m.irs.find((i: any) => i.id === "notes.domain").decisions).toBeGreaterThan(0);
    // One run alone: the same shape, without the state of the targets.
    const one = api.metrics(session.root, "test") as any;
    expect(one.run).toBe("test");
    expect(one.targets).toBeUndefined();
    expect(one.total.calls).toBe(m.total.calls);
  });
});
