import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parse } from "yaml";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { Workspace } from "../src/core/workspace.js";
import { planTarget } from "../src/core/generate/plan.js";
import { frozenSample } from "./support/code-side.js";
import { approveAs } from "./support/signers.js";
import { freeze } from "./support/stand-in.js";

const REPO = join(import.meta.dirname, "..");
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers.flatMap((l) => l.diagnostics.map((d) => d.ruleId));
const PRIVATE = "_AXSSetAutomationEnabled";

/** The sample with iOS view tests on or off, frozen up to its app when asked, and generated for iOS. */
async function sample(options: { viewTests: boolean; app?: boolean; change?: (root: string) => void }) {
  const session = await frozenSample(undefined, (root) => {
    if (options.viewTests) {
      const c = join(root, ".sherpa", "config.yaml");
      writeFileSync(c, readFileSync(c, "utf8").replace(/^viewTests: .*$/m, "viewTests: true"));
    }
    options.change?.(root);
  });
  if (options.app !== false) await freeze(session, "notes.app");
  const result = await api.generateRun(session, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
  return session;
}

const project = (root: string) => readFileSync(join(root, "generated/ios/App/Notes.xcodeproj/project.pbxproj"), "utf8");
const scheme = (root: string) => readFileSync(join(root, "generated/ios/App/Notes.xcodeproj/xcshareddata/xcschemes/Notes.xcscheme"), "utf8");

/** The block of one object of an Xcode project, by the comment after its id. */
function objectBlock(pbxproj: string, comment: string, isa: string): string {
  const blocks = pbxproj.split(/\n\t\t(?=[0-9A-F]{24} \/\*)/);
  const found = blocks.find((b) => b.includes(`/* ${comment} */ = {`) && b.includes(`isa = ${isa};`));
  if (!found) throw new Error(`no ${isa} ${comment} in the project`);
  return found;
}

describe("the iOS test host of the view tests (0109)", { timeout: 600_000 }, () => {
  it("is generated only when iOS view tests are on: with them off the app project, the package and the plan are as they were", async () => {
    const off = await sample({ viewTests: false });
    const units = planTarget(Workspace.load(off.root), "ios").units;
    expect(units.some((u) => u.path.startsWith("App/TestHost/") || u.kind === "viewTests" || u.hosted)).toBe(false);
    expect(project(off.root)).not.toMatch(/TEST_HOST|BUNDLE_LOADER|bundle\.unit-test|ViewTests/);
    expect(scheme(off.root)).not.toContain("TestAction");

    const on = await sample({ viewTests: true });
    const paths = planTarget(Workspace.load(on.root), "ios").units.map((u) => u.path);
    expect(paths).toEqual(expect.arrayContaining(["App/TestHost/NotesFeatureViewTests/ViewTests.swift", "App/TestHost/NotesFeatureViewTests/views.json", "App/TestHost/NotesFeatureViewTests/vectors.json"]));
    expect(paths.some((p) => p.startsWith("Tests/") && /ViewTests\.swift$|views\.json$/.test(p))).toBe(false);
    // The package's tests are as they were: the view tests are in the test host, not among them.
    expect(readFileSync(join(on.root, "generated/ios/Package.swift"), "utf8")).toBe(readFileSync(join(off.root, "generated/ios/Package.swift"), "utf8"));
    const pbxproj = project(on.root);
    const host = objectBlock(pbxproj, "NotesFeatureViewTests", "PBXNativeTarget");
    expect(host).toContain('productType = "com.apple.product-type.bundle.unit-test"');
    expect(pbxproj).toContain('TEST_HOST = "$(BUILT_PRODUCTS_DIR)/Notes.app/Notes";');
    expect(pbxproj).toContain('BUNDLE_LOADER = "$(TEST_HOST)";');
    expect(scheme(on.root)).toMatch(/<TestAction[\s\S]*BlueprintName = "NotesFeatureViewTests"[\s\S]*<\/TestAction>/);
    expect(JSON.parse(readFileSync(join(on.root, "generated/ios/App/TestHost/NotesFeatureViewTests/views.json"), "utf8"))).toEqual(api.viewVectorsOf(on.root, "notes.feature"));
    // The six changes of 0105 are in the template.
    const swift = readFileSync(join(on.root, "generated/ios/App/TestHost/NotesFeatureViewTests/ViewTests.swift"), "utf8");
    for (const change of ["UIWindow(windowScene:", PRIVATE, ".milliseconds(150)", "NavigationStack { view }", 'NSSelectorFromString("accessibilityIdentifier")', "nodes.contains(", "accessibilityPlaceholderValue", "Bundle(for: ViewTests.self)"]) expect(swift).toContain(change);
    expect(swift).not.toContain("Bundle.module");
  });

  it("runs at G3 of the feature in the app's test host, and the engine compares the trees", async () => {
    const session = await sample({ viewTests: true });
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(gate.layers[0]!.status).toBe("pass");
    expect(session.tools.ran).toContain("viewTests");
    expect(gate.packet!["views"]).toMatchObject({ steps: expect.any(Number), compared: (gate.packet!["views"] as { steps: number }).steps });

    session.tools.view = (_target, line) => (line.scenario === "listShowsSavedNotes" && line.step === 1 ? { ...line, tree: line.tree.filter((e: any) => e.id !== "addNote") } : line);
    expect(new Set(rules(await api.gateRun(session, "G3", "notes.feature@ios")))).toEqual(new Set(["view/hidden"]));
  });

  it("view/host: no frozen app holds the feature, or the test host did not run", async () => {
    const alone = await sample({ viewTests: true, app: false });
    expect(rules(await api.gateRun(alone, "G3", "notes.feature@ios"))).toEqual(["view/host"]);

    const session = await sample({ viewTests: true });
    session.tools.viewTests = { code: 65, output: "error: unable to find a destination" };
    const gate = await api.gateRun(session, "G3", "notes.feature@ios");
    expect(rules(gate)).toContain("view/host");
    expect(gate.layers[0]!.diagnostics.find((d) => d.ruleId === "view/host")!.message).toMatch(/unable to find a destination/);
  });
});

describe("the private API of the test host never reaches the app (0109)", { timeout: 600_000 }, () => {
  it("is named only in the hosted view tests: no other unit, and the app target's sources are its own folder only", async () => {
    const session = await sample({ viewTests: true });
    const plan = planTarget(Workspace.load(session.root), "ios");
    const naming = plan.units.filter((u) => u.content.includes(PRIVATE) || u.content.includes("libAccessibility"));
    expect(naming.map((u) => [u.path, u.hosted])).toEqual([["App/TestHost/NotesFeatureViewTests/ViewTests.swift", true]]);
    // The app target builds its own folder only; the test host's folder belongs to the test bundle alone.
    const pbxproj = project(session.root);
    const app = objectBlock(pbxproj, "Notes", "PBXNativeTarget");
    expect(app).toMatch(/fileSystemSynchronizedGroups = \(\n\t\t\t\t[0-9A-F]{24} \/\* Notes \*\/,\n\t\t\t\);/);
    expect(app).not.toContain("TestHost");
    expect(app).toContain('productType = "com.apple.product-type.application"');
    expect(objectBlock(pbxproj, "NotesFeatureViewTests", "PBXNativeTarget")).toContain("TestHost/NotesFeatureViewTests");
    // The archive builds the app alone: the test bundle is no entry of the build action.
    const build = /<BuildAction[\s\S]*?<\/BuildAction>/.exec(scheme(session.root))![0];
    expect(build).not.toContain("ViewTests");
    // The pack says what only the test host may name.
    expect(parse(readFileSync(join(REPO, "packs/ios/pack.yaml"), "utf8")).viewTests.hostOnly).toEqual([PRIVATE, "libAccessibility.dylib"]);
  });

  it("G4 layer 5 fails with project/private-api when the release product or a source the app links names it", async () => {
    const complete = async (change?: (root: string) => void) => {
      const session = await sample({ viewTests: true, change });
      const android = await api.generateRun(session, "android");
      if (!android.ok) throw new Error(JSON.stringify(android.irs));
      for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(session, "G3", `${ir}@${target}`);
      return session;
    };
    const clean = await complete();
    clean.tools.declared = (_target, facts) => facts;
    const passed = await api.gateRun(clean, "G4", "notes.app");
    expect(rules(passed)).not.toContain("project/private-api");

    clean.tools.declared = (target, facts) => (target === "ios" ? [...facts, { kind: "private-api", value: PRIVATE }] : facts);
    const product = await api.gateRun(clean, "G4", "notes.app");
    expect(product.layers.at(-1)).toMatchObject({ name: "project", status: "fail" });
    expect(product.layers.at(-1)!.diagnostics.find((d) => d.ruleId === "project/private-api")!.message).toMatch(/release product contains _AXSSetAutomationEnabled/);

    const owned = await complete((root) => {
      const dir = join(root, "native/ios/NoteStore/Sources/NoteStore");
      const file = readdirSync(dir).find((n) => n.endsWith(".swift"))!;
      appendFileSync(join(dir, file), `\n// dlsym(handle, "${PRIVATE}")\n`);
    });
    const source = await api.gateRun(owned, "G4", "notes.app");
    expect(source.layers.at(-1)!.diagnostics.filter((d) => d.ruleId === "project/private-api").map((d) => d.file)).toEqual([expect.stringMatching(/^native\/ios\/NoteStore\/Sources\/NoteStore\/.*\.swift$/)]);
  });

  it("the pack's declared command says which test-host-only names a product holds", () => {
    const dir = mkdtempSync(join(tmpdir(), "sherpa-declared-"));
    const app = join(dir, "Notes.app");
    mkdirSync(app);
    writeFileSync(join(app, "Info.plist"), '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>CFBundleName</key><string>Notes</string></dict></plist>\n');
    writeFileSync(join(app, "Notes"), Buffer.concat([Buffer.from([0xcf, 0xfa, 0xed, 0xfe]), Buffer.from("main")]));
    const run = () => execFileSync(process.execPath, [join(REPO, "packs/ios/scripts/declared.mjs"), app, `${PRIVATE},libAccessibility.dylib`], { encoding: "utf8" });
    expect(run()).not.toContain('"private-api"');
    writeFileSync(join(app, "Notes"), Buffer.concat([Buffer.from([0xcf, 0xfa, 0xed, 0xfe]), Buffer.from(`\0${PRIVATE}\0`)]));
    expect(run()).toContain(`SHERPA-DECLARED {"kind":"private-api","value":"${PRIVATE}"}`);
  });
});
