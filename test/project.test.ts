import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { deliveryOf } from "../src/core/app.js";
import { Workspace } from "../src/core/workspace.js";
import { frozenSample } from "./support/code-side.js";
import { approveAs, OWNER } from "./support/signers.js";
import { edit, freeze, IR } from "./support/stand-in.js";

const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers.flatMap((l) => l.diagnostics.map((d) => d.ruleId));
const layers = (result: { layers: { name: string; status: string }[] }) => result.layers.map((l) => [l.name, l.status]);

/** The store asks for the motion sensor: a capability with its purpose in both languages of the sample. */
const motion = (root: string) =>
  edit(root, IR("note-store.port"), (data) => {
    data.capabilities = [{ capability: "motion", purpose: { en: "Counts your steps while you write.", it: "Conta i passi mentre scrivi." } }];
  });

async function generated(change?: (root: string) => void) {
  const session = await frozenSample(undefined, change);
  await freeze(session, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(session, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  return session;
}

async function complete(change?: (root: string) => void) {
  const session = await generated(change);
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(session, "G3", `${ir}@${target}`);
  return session;
}

describe("the generated app project (M16)", { timeout: 600_000 }, () => {
  it("the sample delivers an app on both targets, through the one seam M17 extends", async () => {
    const session = await generated();
    const ws = Workspace.load(session.root);
    for (const target of ["ios", "android"]) expect(deliveryOf(ws, ws.file("notes.app"), target)).toBe("app");
    expect(deliveryOf(ws, ws.file("notes.feature"), "ios")).toBeUndefined();
    const entry = readFileSync(join(session.root, "generated/ios/App/Notes/NotesApp.swift"), "utf8");
    expect(entry).toContain("public func makeNotesApp(_ environment: SherpaEnvironment) -> NotesAppRoot");
    expect(entry).toContain("store: makeNoteStore(environment: NoteStoreEnvironment(files: environment.files, request: environment.request))");
    const main = readFileSync(join(session.root, "generated/android/app/src/main/kotlin/generated/notes/app/main/MainActivity.kt"), "utf8");
    expect(main).toContain("store = makeNoteStore(NoteStoreEnvironment(environment.files, environment.request, environment.platform))");
    expect(readFileSync(join(session.root, "generated/ios/App/Config/Release.xcconfig"), "utf8")).toContain("SHERPA_APP_ID_RELEASE = local.sherpa.notesapp");
    expect(readFileSync(join(session.root, "generated/android/app/release.properties"), "utf8")).toContain("versionCode=0");
  });

  it("what Xcode leaves in a project is no drift; an edited project file is", async () => {
    const session = await generated();
    const state = join(session.root, "generated/ios/App/Notes.xcodeproj/xcuserdata/someone.xcuserdatad/UserInterfaceState.xcuserstate");
    mkdirSync(join(state, ".."), { recursive: true });
    writeFileSync(state, "state");
    writeFileSync(join(session.root, "generated/android/app/local.properties"), "sdk.dir=/somewhere\n");
    expect(api.driftCheck(session.root).entries).toEqual([]);
    const plist = join(session.root, "generated/ios/App/Info.plist");
    writeFileSync(plist, readFileSync(plist, "utf8").replace("<string>Notes</string>", "<string>Other</string>"));
    expect(api.driftCheck(session.root, "ios").entries.map((e) => [e.path, e.state])).toEqual([["generated/ios/App/Info.plist", "edited"]]);
  });

  it("a release changes the release units and reopens no G3: they are outside its hash", async () => {
    const session = await complete();
    api.targetLink(session.root, "ios", ["team=ABCDE12345", "appId@debug=dev.example.notes.debug", "appId@release=dev.example.notes"], { key: OWNER });
    api.releaseCut(session.root, "notes.app", "1.0.0", OWNER);
    for (const target of ["ios", "android"]) await api.generateRun(session, target);
    expect(readFileSync(join(session.root, "generated/ios/App/Config/Release.xcconfig"), "utf8")).toContain("MARKETING_VERSION = 1.0.0");
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect((gate.packet as any).targets.ios.g3.open).toEqual([]);
    expect((gate.packet as any).targets.android.g3.open).toEqual([]);
    expect(gate.status).toBe("pass");
  });
});

describe("G3 on what code people own asks for", { timeout: 600_000 }, () => {
  it("capability/undeclared: the module uses the motion sensor and the port does not say so", async () => {
    const session = await frozenSample();
    const file = join(session.root, "native/ios/NoteStore/Sources/NoteStore/Steps.swift");
    writeFileSync(file, "import CoreMotion\n\nlet pedometer = CMPedometer()\n");
    expect(rules(await api.gateRun(session, "G3", "notes.note-store@ios"))).toContain("capability/undeclared");
  });

  it("a declared capability lets the module use its APIs", async () => {
    const session = await frozenSample(undefined, motion);
    writeFileSync(join(session.root, "native/ios/NoteStore/Sources/NoteStore/Steps.swift"), "import CoreMotion\n\nlet pedometer = CMPedometer()\n");
    expect(rules(await api.gateRun(session, "G3", "notes.note-store@ios"))).not.toContain("capability/undeclared");
  });

  it("privacy/reason: a required-reason API with no mark of the port giving its reason", async () => {
    const session = await frozenSample();
    writeFileSync(join(session.root, "native/ios/NoteStore/Sources/NoteStore/Settings.swift"), 'import Foundation\n\nlet seen = UserDefaults.standard.bool(forKey: "seen")\n');
    const gate = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(rules(gate)).toContain("privacy/reason");
    expect(gate.layers[0]!.diagnostics.find((d) => d.ruleId === "privacy/reason")!.message).toMatch(/annotations\.marks\.ios\.reasons\.userDefaults: \[CA92\.1/);
  });

  it("port/provider: a module that exports no factory", async () => {
    const session = await frozenSample();
    rmSync(join(session.root, "native/android/notestore/src/main/kotlin/notestore/Factory.kt"));
    expect(rules(await api.gateRun(session, "G3", "notes.note-store@android"))).toContain("port/provider");
  });
});

describe("G4 layer 5, project", { timeout: 600_000 }, () => {
  it("passes on both targets when the product declares what the IR derives, and warns of the placeholder icon", async () => {
    const session = await complete(motion);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate)).toEqual([["drift", "pass"], ["integrated", "pass"], ["parity", "pass"], ["pipeline", "pass"], ["project", "pass"]]);
    expect(gate.layers[4]!.diagnostics.map((d) => [d.ruleId, d.severity])).toEqual([["project/icon", "warning"], ["project/icon", "warning"]]);
    expect((gate.packet as any).project.ios).toMatchObject({ release: "pass", expected: 1 });
    expect(session.tools.ran).toEqual(expect.arrayContaining(["buildApp", "release", "declared"]));
  });

  it("project/undeclared: the product lacks a value the IR derives; project/extra: it declares one nobody explains", async () => {
    const session = await complete(motion);
    session.tools.declared = (target, facts) => (target === "ios" ? [...facts.filter((f) => f.value !== "NSMotionUsageDescription"), { kind: "usage", value: "NSCameraUsageDescription" }] : facts);
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(layers(gate).at(-1)).toEqual(["project", "fail"]);
    expect(rules(gate).filter((r) => r.startsWith("project/") && r !== "project/icon").sort()).toEqual(["project/extra", "project/undeclared"]);
  });

  it("an unsigned release build that fails fails the layer and names the target", async () => {
    const session = await complete();
    session.tools.release = { code: 65, output: "error: no such module 'NoteStore'" };
    const gate = await api.gateRun(session, "G4", "notes.app");
    expect(rules(gate)).toEqual(expect.arrayContaining(["project/release"]));
    expect(gate.layers.at(-1)!.diagnostics.find((d) => d.ruleId === "project/release")!.message).toMatch(/^ios: the unsigned release build fails/);
  });
});
