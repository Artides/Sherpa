import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { deliveryChoice, deliveryOf } from "../src/core/app.js";
import { signRecord } from "../src/core/release.js";
import { Workspace } from "../src/core/workspace.js";
import { frozenLibrary, LIBRARY_BRIEF, libraryBriefed } from "./support/library.js";
import { approveAs, OWNER } from "./support/signers.js";
import { edit, IR } from "./support/stand-in.js";

const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers.flatMap((l) => l.diagnostics.map((d) => d.ruleId));
const layers = (result: { layers: { name: string; status: string }[] }) => result.layers.map((l) => [l.name, l.status]);
const BRIEF = ".sherpa/briefs/notes.brief.yaml";

/** The store asks for the motion sensor: a capability with its purpose in both languages of the sample. */
const motion = (root: string) =>
  edit(root, IR("note-store.port"), (data) => {
    data.capabilities = [{ capability: "motion", purpose: { en: "Counts your steps while you write.", it: "Conta i passi mentre scrivi." } }];
  });

/** The library fixture generated for both targets. */
async function generated(change?: (root: string) => void) {
  const session = await frozenLibrary(undefined, change);
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(session, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  return session;
}

/** ... and approved at G3 on both targets, so that G4 reaches its layer 5. */
async function complete(change?: (root: string) => void) {
  const session = await generated(change);
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(session, "G3", `${ir}@${target}`);
  return session;
}

const read = (root: string, path: string) => readFileSync(join(root, path), "utf8");

describe("delivery in the brief (M17)", { timeout: 600_000 }, () => {
  it("the ninth answer settles delivery: the brief says it, G1 passes, and its packet says it in one sentence", async () => {
    const session = await libraryBriefed();
    const brief = parse(read(session.root, BRIEF));
    expect(brief.delivery).toEqual(LIBRARY_BRIEF.delivery);
    const gate = await api.gateRun(session, "G1", "notes");
    expect(gate.status).toBe("pass");
    expect(gate.packet!["delivery"]).toBe("On iOS, a library for an app you already have; on Android, a library for an app you already have.");
    // Each entry is traced to the turns it cites, as a statement is.
    expect(session.provider.calls.map((c) => c.label)).toEqual(expect.arrayContaining(["g1.trace:notes:delivery.ios", "g1.trace:notes:delivery.android"]));
  });

  it("brief/delivery: a target with no entry, and an entry that cites no answer of the developer", async () => {
    const session = await libraryBriefed(undefined, { brief: { ...LIBRARY_BRIEF, delivery: [{ target: "ios", form: "library", turns: [18] }] } });
    const gate = await api.gateRun(session, "G1", "notes");
    expect(gate.status).toBe("fail");
    const found = gate.layers[0]!.diagnostics.filter((d) => d.ruleId === "brief/delivery").map((d) => d.message);
    expect(found).toEqual([expect.stringMatching(/the delivery of ios cites no turn of the developer/), expect.stringMatching(/and not on android: every target has an entry, or none has/)]);
  });

  it("an invented delivery, which the verifier cannot trace to the turns cited, blocks G1", async () => {
    const session = await libraryBriefed((call) => (call.label === "g1.trace:notes:delivery.android" ? { label: call.label, output: { supported: false, quote: "", reason: "The developer never said how Android is delivered." } } : undefined));
    const gate = await api.gateRun(session, "G1", "notes");
    expect(gate.status).toBe("fail");
    expect(layers(gate)).toEqual([["deterministic", "pass"], ["verifier", "fail"]]);
    expect(gate.layers[1]!.findings.map((f) => f.id)).toEqual(["g1.untraced:delivery.android"]);
  });

  it("delivery/unsupported: a form the target's pack does not offer", async () => {
    const session = await libraryBriefed();
    const pack = join(session.root, ".sherpa/packs/android/pack.yaml");
    const data = parse(readFileSync(pack, "utf8"));
    delete data.deliver.library;
    writeFileSync(pack, stringify(data, { lineWidth: 0 }));
    const gate = await api.gateRun(session, "G1", "notes");
    expect(rules(gate)).toContain("delivery/unsupported");
  });
});

describe("the one seam: config, brief, default (M17)", { timeout: 600_000 }, () => {
  it("delivery/mismatch: the config says app where the brief says library; the check, generate and G4 refuse it", async () => {
    const session = await generated();
    edit(session.root, ".sherpa/config.yaml", (c) => (c.delivery = { ios: "app" }));
    const found = api.irCheck(session.root).diagnostics.filter((d) => d.ruleId === "delivery/mismatch");
    expect(found.map((d) => d.message)).toEqual([expect.stringMatching(/^delivery\.ios is app/)]);
    await expect(api.generateRun(session, "ios")).rejects.toThrow(/delivery\/mismatch/);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "fail"]]);
    expect(rules(gate)).toContain("delivery/mismatch");
  });

  it("delivery/unsupported on the check: a composition delivered in a form its target's pack does not offer", async () => {
    const session = await generated();
    const pack = join(session.root, ".sherpa/packs/android/pack.yaml");
    const data = parse(readFileSync(pack, "utf8"));
    delete data.deliver.library;
    writeFileSync(pack, stringify(data, { lineWidth: 0 }));
    expect(api.irCheck(session.root).diagnostics.filter((d) => d.ruleId === "delivery/unsupported").map((d) => d.message)).toEqual([expect.stringMatching(/is delivered on android as a library/)]);
  });

  it("the config agreeing with the brief is its source; with neither, a target delivers an app", async () => {
    const session = await generated();
    let ws = Workspace.load(session.root);
    for (const target of ["ios", "android"]) expect(deliveryChoice(ws, ws.file("notes.app")!, target)).toMatchObject({ form: "library", source: "brief" });
    edit(session.root, ".sherpa/config.yaml", (c) => (c.delivery = { ios: "library", android: "library" }));
    ws = Workspace.load(session.root);
    expect(deliveryChoice(ws, ws.file("notes.app")!, "ios")).toMatchObject({ form: "library", source: "config" });
    expect(api.status(session.root).delivery).toEqual({ "notes.app": { ios: { form: "library", source: "config" }, android: { form: "library", source: "config" } } });
    rmSync(join(session.root, BRIEF));
    edit(session.root, ".sherpa/config.yaml", (c) => delete c.delivery);
    ws = Workspace.load(session.root);
    expect(deliveryOf(ws, ws.file("notes.app")!, "ios")).toBe("app");
    expect(deliveryChoice(ws, ws.file("notes.app")!, "ios")).toMatchObject({ form: "app", source: "default" });
  });
});

describe("generating a library (M17)", { timeout: 600_000 }, () => {
  it("writes the library and its consumer app, and no app project, on both targets", async () => {
    const session = await generated();
    const { root } = session;
    expect(existsSync(join(root, "generated/ios/App"))).toBe(false);
    expect(existsSync(join(root, "generated/android/app"))).toBe(false);
    const entry = read(root, "generated/ios/Library/Sources/Notes/Notes.swift");
    expect(entry).toContain("public func makeNotesApp(_ environment: SherpaEnvironment, overrides: NotesAppOverrides = .init()) -> NotesAppRoot");
    expect(entry).toContain("store: overrides.store ?? makeNoteStore(environment: NoteStoreEnvironment(files: environment.files, request: environment.request))");
    expect(read(root, "generated/ios/Library/Package.swift")).toContain('.library(name: "Notes", targets: ["Notes"])');
    expect(read(root, "generated/ios/Library/Package.swift")).toContain('.target(name: "NoteStore", dependencies: ["NotesNoteStore", "NotesDomain"]), // from native/ios/NoteStore');
    expect(read(root, "generated/ios/Consumer/Package.swift")).toContain('.package(path: "../library/Notes")');
    expect(read(root, "generated/ios/Consumer/Sources/ConsumerKit/Wiring.swift")).toContain("overrides: .init(store: ConsumerNoteStore(files: files))");
    const kotlin = read(root, "generated/android/library/src/main/kotlin/generated/notes/app/library/Notes.kt");
    expect(kotlin).toContain("store = overrides.store ?: makeNoteStore(NoteStoreEnvironment(environment.files, environment.request, environment.platform))");
    expect(read(root, "generated/android/consumer/build.gradle.kts")).toContain('implementation("sherpa.stage:notes-app-library:0.0.0-stage")');
    expect(read(root, "generated/android/library/release.properties")).toContain("artifact=notes-app-library");
  });

  it("api.json is the surface derived from the frozen IR, the same as the API gives it, and no feature is in it", async () => {
    const session = await generated();
    const ios = JSON.parse(read(session.root, "generated/ios/Library/api.json"));
    const { signature: _s, ...composition } = api.librarySurfaceOf(session.root, "notes.app", "ios").elements[0]! as any;
    expect(ios.elements[0]).toEqual(composition);
    expect(ios.elements.map((e: any) => e.key)).toEqual(["notes.app", "notes.domain#InvalidNote", "notes.domain#Note", "notes.domain#NoteLifecycle", "notes.domain#NoteStatus", "notes.note-store#Unavailable", "notes.note-store#list", "notes.note-store#save"]);
    expect(ios.declarations.map((d: any) => d.name)).toEqual(expect.arrayContaining(["SherpaEnvironment", "makeNotesApp", "NotesAppOverrides", "NotesAppRoot", "NotesAppRootView", "NoteStore", "NoteStoreError", "NoteStoreContract", "FakeNoteStore", "makeNoteStore", "Note", "NoteLifecycle"]));
    expect(ios.elements.some((e: any) => e.ir === "notes.feature")).toBe(false);
    // The same elements on both targets: the surface is the IR's, and only its declarations are each language's.
    const android = JSON.parse(read(session.root, "generated/android/library/api.json"));
    expect(android.elements).toEqual(ios.elements);
    expect(android.declarations.map((d: any) => d.name)).toContain("NoteStoreResult");
  });

  it("INTEGRATION.md names every capability the app declares for the library, in both languages, and the xcconfig carries the key", async () => {
    const session = await generated(motion);
    const ios = read(session.root, "generated/ios/Library/INTEGRATION.md");
    expect(ios).toContain("| motion | `NSMotionUsageDescription` | en: Counts your steps while you write. |");
    expect(ios).toContain("| motion | `NSMotionUsageDescription` | it: Conta i passi mentre scrivi. |");
    expect(read(session.root, "generated/ios/Library/Sherpa-InfoPlist.xcconfig")).toContain("INFOPLIST_KEY_NSMotionUsageDescription = Counts your steps while you write.");
    const android = read(session.root, "generated/android/library/INTEGRATION.md");
    expect(android).toMatch(/\| motion \| `android\.permission\.ACTIVITY_RECOGNITION` \| it: Conta i passi mentre scrivi\. \|/);
    expect(read(session.root, "generated/android/library/src/main/AndroidManifest.xml")).toContain('<uses-permission android:name="android.permission.ACTIVITY_RECOGNITION" />');
  });
});

describe("G3 on a library (M17)", { timeout: 600_000 }, () => {
  it("builds the library and finds its public declarations to be the surface", async () => {
    const session = await generated();
    for (const target of ["ios", "android"]) {
      const gate = await api.gateRun(session, "G3", `notes.app@${target}`);
      expect([gate.layers[0]!.status, gate.layers[0]!.diagnostics.filter((d) => d.severity === "error")], target).toEqual(["pass", []]);
    }
    expect(session.tools.ran.filter((r) => r === "buildLibrary")).toHaveLength(2);
    expect(session.tools.ran).not.toContain("buildApp");
  });

  it("library/extra-public: a public declaration of a module the library ships that the surface does not name", async () => {
    const session = await generated();
    writeFileSync(join(session.root, "native/ios/NoteStore/Sources/NoteStore/Helper.swift"), "public struct NoteCache {\n  public init() {}\n}\n");
    const sample = join(session.root, "native/android/notestore/src/main/kotlin/notestore/JsonFileNoteStore.kt");
    writeFileSync(sample, readFileSync(sample, "utf8").replace("internal class JsonFileNoteStore", "public class JsonFileNoteStore"));
    const ios = await api.gateRun(session, "G3", "notes.app@ios");
    expect(ios.layers[0]!.diagnostics.filter((d) => d.ruleId === "library/extra-public").map((d) => d.message)).toEqual([expect.stringMatching(/NoteCache/)]);
    const android = await api.gateRun(session, "G3", "notes.app@android");
    expect(android.layers[0]!.diagnostics.filter((d) => d.ruleId === "library/extra-public").map((d) => d.message)).toEqual([expect.stringMatching(/JsonFileNoteStore/)]);
  });

  it("library/missing-public: the surface names a declaration that no module the library ships makes public", async () => {
    const session = await generated();
    const factory = join(session.root, "native/ios/NoteStore/Sources/NoteStore/Factory.swift");
    writeFileSync(factory, readFileSync(factory, "utf8").replace("public func makeNoteStore", "func makeNoteStore"));
    const gate = await api.gateRun(session, "G3", "notes.app@ios");
    expect(gate.layers[0]!.diagnostics.filter((d) => d.ruleId === "library/missing-public").map((d) => d.message)).toEqual([expect.stringMatching(/makeNoteStore/)]);
  });

  it("a library that does not build fails G3, with what the build said", async () => {
    const session = await generated();
    session.tools.buildLibrary = { code: 65, output: "error: cannot find 'makeNoteStore' in scope" };
    const gate = await api.gateRun(session, "G3", "notes.app@ios");
    expect(gate.status).toBe("fail");
    expect(JSON.stringify(gate.layers[0]!.diagnostics)).toContain("cannot find 'makeNoteStore' in scope");
  });
});

describe("G4 layer 5, consumer (M17)", { timeout: 600_000 }, () => {
  it("stages the library, builds a consumer app against it, reads what it declares and runs the contract on its own port", async () => {
    const session = await complete();
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "pass"], ["integrated", "pass"], ["parity", "pass"], ["pipeline", "pass"], ["consumer", "pass"]]);
    expect(gate.status).toBe("pass");
    const ran = session.tools.ran;
    for (const step of ["stage", "buildConsumer", "declared", "override"]) expect(ran.filter((r) => r === step), step).toHaveLength(2);
    expect(ran).not.toContain("release");
    const packet = (gate.packet as any).consumer;
    expect(Object.keys(packet)).toEqual(["ios", "android"]);
  });

  it("library/consumer-build: the consumer app does not build against the staged library", async () => {
    const session = await complete();
    session.tools.buildConsumer = { code: 65, output: "error: no such module 'Notes'" };
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate).at(-1)).toEqual(["consumer", "fail"]);
    expect(rules(gate)).toEqual(expect.arrayContaining(["library/consumer-build"]));
    expect(gate.layers.at(-1)!.diagnostics.find((d) => d.ruleId === "library/consumer-build")!.message).toMatch(/no such module 'Notes'/);
  });

  it("library/undeclared: the consumer app lacks what INTEGRATION.md tells it to declare; library/extra: the library brings one nobody explains", async () => {
    const session = await complete(motion);
    session.tools.declared = (target, facts) => [...facts.filter((f) => f.kind !== "usage"), ...(target === "android" ? [{ kind: "permission", value: "android.permission.CAMERA" }] : [])];
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate).at(-1)).toEqual(["consumer", "fail"]);
    const found = gate.layers.at(-1)!.diagnostics.map((d) => [d.ruleId, d.message.split(":")[0]]);
    expect(found).toEqual(expect.arrayContaining([["library/undeclared", "ios"], ["library/extra", "android"]]));
    expect(gate.layers.at(-1)!.diagnostics.find((d) => d.ruleId === "library/undeclared")!.message).toMatch(/NSMotionUsageDescription/);
  });

  it("library/override: the consumer's own port breaks the contract the library ships", async () => {
    const session = await complete();
    session.tools.override = (lines) => lines.map((l) => l.replace(/"result":\[\]/, '"result":[{"id":"x"}]'));
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate).at(-1)).toEqual(["consumer", "fail"]);
    expect(rules(gate)).toContain("library/override");
  });
});

describe("the release of a library (M17)", { timeout: 600_000 }, () => {
  it("a first cut is at least 0.1.0, records the surface and has no build number", async () => {
    const session = await complete();
    expect(api.releasePropose(session.root, "notes.app")).toMatchObject({ library: true, minimum: "0.1.0" });
    const cut = api.releaseCut(session.root, "notes.app", "0.1.0", OWNER);
    expect(cut.build).toBe(0);
    const head = api.releaseShow(session.root, "notes.app").head as any;
    expect(head.release.build).toBeUndefined();
    expect(Object.keys(head.release.surface.elements)).toContain("notes.domain#Note");
    expect(head.release.surface.closure).toMatchObject({ "notes.app": "0.1.0", "notes.domain": "0.1.0" });
  });

  it("release/semver: a surface element gone since the last release asks a major version, and a minor one is refused", async () => {
    const session = await complete();
    api.releaseCut(session.root, "notes.app", "1.0.0", OWNER);
    // The last release published one more element than the library has now.
    signRecord(Workspace.load(session.root), "notes.app", (head) => ({ ...head, release: { ...head.release!, surface: { ...head.release!.surface!, elements: { ...head.release!.surface!.elements, "notes.domain#Gone": `sha256:${"0".repeat(64)}` } } } }), OWNER);
    const proposed = api.releasePropose(session.root, "notes.app");
    expect(proposed).toMatchObject({ minimum: "2.0.0", level: "major" });
    expect(proposed.reasons).toEqual(expect.arrayContaining([expect.stringMatching(/notes\.domain#Gone was part of the surface and is gone/)]));
    expect(() => api.releaseCut(session.root, "notes.app", "1.1.0", OWNER)).toThrow(/release\/semver: the library's next release is at least 2\.0\.0/);
    expect(api.releaseCut(session.root, "notes.app", "2.0.0", OWNER).version).toBe("2.0.0");
  });

  it("G5 of a library: record, G4, floors, this machine and the package, then an owner's approval; the token only in the environment", async () => {
    const session = await complete();
    process.env["SHERPA_IOS_REGISTRY_TOKEN"] = "env:SHERPA_TEST_REGISTRY";
    process.env["SHERPA_TEST_REGISTRY"] = "the-registry-token";
    try {
      api.targetLink(session.root, "ios", ["coordinates=NotesKit", "registry=https://registry.example.invalid/swift"], { key: OWNER });
      api.releaseCut(session.root, "notes.app", "0.1.0", OWNER);
      for (const target of ["ios", "android"]) await api.generateRun(session, target);
      const gate = await api.gateRun(session, "G5", "notes.app@ios");
      expect(layers(gate)).toEqual([["record", "pass"], ["g4", "pass"], ["floors", "pass"], ["local", "pass"], ["package", "pass"], ["approval", "needs-human"]]);
      const packet = gate.packet as any;
      expect(packet.form).toBe("library");
      expect(packet.release).toMatchObject({ version: "0.1.0" });
      expect(packet.release.build).toBeUndefined();
      expect(packet.library).toMatchObject({ coordinates: "NotesKit", registry: "https://registry.example.invalid/swift" });
      expect(read(session.root, "generated/ios/Library/release.json")).toContain('"version": "0.1.0"');
      const calls = session.tools.calls.filter((c) => c.name === "packageLibrary" || c.name === "check");
      expect(calls.map((c) => c.name)).toEqual(expect.arrayContaining(["packageLibrary", "check"]));
      for (const c of calls) expect(c.args.join(" ")).not.toContain("the-registry-token");
      expect(session.tools.calls.find((c) => c.name === "check" && c.args[0]!.endsWith("check-registry.mjs"))!.env).toMatchObject({ SHERPA_REGISTRY_TOKEN: "the-registry-token" });
      const { approval } = await approveAs(session, "G5", "notes.app@ios");
      expect(approval).toBeDefined();
    } finally {
      delete process.env["SHERPA_IOS_REGISTRY_TOKEN"];
      delete process.env["SHERPA_TEST_REGISTRY"];
    }
  });
});
