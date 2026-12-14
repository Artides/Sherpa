import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { Workspace } from "../src/core/workspace.js";
import { planTarget } from "../src/core/generate/plan.js";
import { frozenSample } from "./support/code-side.js";
import { IR, edit, freeze } from "./support/stand-in.js";
import { HOOKS, optional } from "./support/hooks.js";

const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers[0]!.diagnostics.map((d) => d.ruleId);

/** The sample frozen with two neutral hooks on its feature, and view tests when asked for, generated for iOS. */
async function hooked(options: { viewTests?: boolean; hooks?: boolean } = {}) {
  const session = await frozenSample(undefined, (root) => {
    if (options.hooks !== false) edit(root, IR("notes.feature"), (d) => (d.hooks = HOOKS));
    if (options.viewTests) { const c = join(root, ".sherpa", "config.yaml"); writeFileSync(c, readFileSync(c, "utf8").replace(/^viewTests: .*$/m, "viewTests: true")); }
  });
  // iOS runs its view tests hosted in the app (0109): the app that holds the feature is frozen too.
  if (options.viewTests) await freeze(session, "notes.app");
  const result = await api.generateRun(session, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
  return session;
}

/** Writes the body of a hook where people put it: native/ios/hooks/<Module>/<Hook>.swift. */
function body(root: string, name: string, text: string): string {
  const dir = join(root, "native", "ios", "hooks", "NotesFeature");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${name}.swift`), text);
  return join(dir, `${name}.swift`);
}

const BOUNCE = `import SwiftUI\nimport NotesFeature\n\n/// Springs the save action when it is pressed.\npublic let saveBounce: NotesFeatureHook = { context in\n  _ = context.node\n}\n`;

describe("view tests in the packs (M14)", () => {
  it("are generated only for the targets the project asks for: with Android only, the iOS plan has none", async () => {
    const plain = await hooked({ hooks: false });
    const units = planTarget(Workspace.load(plain.root), "ios").units.map((u) => u.path);
    expect(units.some((p) => p.endsWith("ViewTests.swift") || p.endsWith("views.json") || p.endsWith("Hooks.swift"))).toBe(false);
    // With them asked for on Android only (0105), Android has them.
    expect(planTarget(Workspace.load(plain.root), "android").units.map((u) => u.path)).toEqual(expect.arrayContaining(["notes-feature/src/test/kotlin/generated/notes/feature/ViewTests.kt", "notes-feature/src/test/resources/views.json"]));

    const session = await hooked({ viewTests: true });
    const paths = planTarget(Workspace.load(session.root), "ios").units.map((u) => u.path);
    expect(paths).toEqual(expect.arrayContaining(["App/TestHost/NotesFeatureViewTests/ViewTests.swift", "App/TestHost/NotesFeatureViewTests/views.json", "Sources/NotesFeature/Hooks.swift"]));
    const views = JSON.parse(readFileSync(join(session.root, "generated/ios/App/TestHost/NotesFeatureViewTests/views.json"), "utf8"));
    expect(views).toEqual(api.viewVectorsOf(session.root, "notes.feature"));
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[0]!.status).toBe("pass");
    expect(gate.packet!["views"]).toMatchObject({ steps: expect.any(Number), compared: expect.any(Number) });
  });

  it("fail G3 when the view hides a button the IR shows: view/hidden", async () => {
    const session = await hooked({ viewTests: true });
    session.tools.view = (_target, line) => (line.scenario === "listShowsSavedNotes" && line.step === 1 ? { ...line, tree: line.tree.filter((e: any) => e.id !== "addNote") } : line);
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(new Set(rules(gate))).toEqual(new Set(["view/hidden"]));
  });

  it("fail G3 when the view test prints nothing for a step: view/unobserved", async () => {
    const session = await hooked({ viewTests: true });
    session.tools.view = (_target, line) => (line.scenario === "emptyListSaysSo" ? undefined : line);
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toContain("view/unobserved");
  });
});

describe("neutral hooks at G3 (M14)", () => {
  it("generates a default that does nothing, and passes with no body", async () => {
    const session = await hooked();
    const hooks = readFileSync(join(session.root, "generated/ios/Sources/NotesFeature/Hooks.swift"), "utf8");
    expect(hooks).toMatch(/saveBounce/);
    expect(hooks).toMatch(/listWarmUp/);
    expect(hooks).not.toMatch(/NoteEditModel|NoteListModel/);
    expect((await api.gateRun(session, "G3", "notes.feature@ios")).layers[0]!.status).toBe("pass");
    expect(session.tools.ran).not.toContain("testHooks");
  });

  it("refuses a body with no declaration in the IR: hook/undeclared", async () => {
    const session = await hooked();
    body(session.root, "Wobble", "import SwiftUI\n");
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toEqual(["hook/undeclared"]);
  });

  it("refuses a body that imports outside the allowlist: hook/import", async () => {
    const session = await hooked();
    body(session.root, "SaveBounce", BOUNCE.replace("import SwiftUI", "import CoreLocation"));
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toEqual(["hook/import"]);
  });

  it("refuses a body that reaches the state holder: hook/state", async () => {
    const session = await hooked();
    body(session.root, "SaveBounce", BOUNCE.replace("_ = context.node", "_ = context.node\n  (context.owner as? NoteEditModel)?.send(.saveTapped)"));
    expect(rules(await api.gateRun(session, "G3", "notes.feature@ios"))).toContain("hook/state");
  });

  it("refuses a neutral hook that hides a button: the view tests with the body differ from those with the default", async () => {
    const session = await hooked({ viewTests: true });
    body(session.root, "SaveBounce", BOUNCE);
    session.tools.view = (_target, line, hooks) => (hooks ? { ...line, tree: line.tree.filter((e: any) => e.id !== "save") } : line);
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(rules(gate)).toContain("hook/observation");
    expect(gate.layers[0]!.diagnostics.find((d) => d.ruleId === "hook/observation")!.message).toMatch(/save/);
  });

  it("refuses a neutral hook that changes what the state holder shows", async () => {
    const session = await hooked();
    body(session.root, "SaveBounce", BOUNCE);
    session.tools.observed = (_target, line, hooks) => (hooks && line.observed.screen === "NoteEdit" ? { ...line, observed: { ...line.observed, state: "saving" } } : line);
    expect(new Set(rules(await api.gateRun(session, "G3", "notes.feature@ios")))).toEqual(new Set(["hook/observation"]));
  });

  it("passes a faithful body, runs the tests a second time with it, and binds the approval to the body", async () => {
    const session = await hooked({ viewTests: true });
    const path = body(session.root, "SaveBounce", BOUNCE);
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[0]!.status).toBe("pass");
    expect(session.tools.ran).toContain("testHooks");
    expect(gate.packet!["hooks"]).toMatchObject({ bodies: ["native/ios/hooks/NotesFeature/SaveBounce.swift"], observations: "identical" });
    writeFileSync(path, BOUNCE.replace("Springs", "Bounces"));
    expect((await api.gateRun(session, "G3", "notes.feature@ios")).artifactHash).not.toBe(gate.artifactHash);
  });
});

describe("optional ports at G3 (M14)", () => {
  it("a target with no module gets the generated default, whose answers hold the contract; the other target keeps its module", async () => {
    const session = await frozenSample(undefined, (root) => {
      edit(root, IR("note-store.port"), (d) => {
        optional(d);
        d.implementations = { android: { module: "native/android/notestore" } };
      });
      // The feature's snapshot of the port follows the port's new interface.
      api.irLink(root);
    });
    rmSync(join(session.root, "native", "ios"), { recursive: true, force: true });
    const result = await api.generateRun(session, "ios");
    expect(result.ok).toBe(true);
    expect(existsSync(join(session.root, "generated/ios/Sources/NotesNoteStore/DefaultNoteStore.swift"))).toBe(true);
    const gate = await api.gateRun(session, "G3", "notes.note-store@ios");
    expect(gate.layers[0]!.status).toBe("pass");
    expect(gate.packet!["contract"]).toMatchObject({ default: true, calls: expect.any(Number) });
    expect(session.tools.ran).not.toContain("contract");
  });
});
