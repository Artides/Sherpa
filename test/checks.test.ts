import { appendFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { Workspace, ruleConflicts, rulesFor, type Rule } from "../src/core/workspace.js";
import { IR, NOW, edit, rulesOf, sampleCopy, standIn } from "./support/stand-in.js";
import { OWNER, freezeAs } from "./support/signers.js";

const DOMAIN = IR("notes.domain");
const FEATURE = IR("notes.feature");
const PORT = IR("note-store.port");
const APP = IR("app.composition");

/** One defect seeded into a copy of the sample, and the rule that must report it. */
const DEFECTS: [string, string, string, (data: any) => void][] = [
  ["a state machine that is not total", "machine/total", DOMAIN, (d) => (d.stateMachines[0].ignored = [])],
  ["a transition to a state that does not exist", "machine/unknown-state", DOMAIN, (d) => (d.stateMachines[0].transitions[0].to = "stored")],
  ["a transition out of a terminal state", "machine/terminal", DOMAIN, (d) => d.stateMachines[0].transitions.push({ id: "back", from: "archived", event: "save", to: "saved", title: "Back", description: "Back." })],
  ["a state nothing reaches", "machine/unreachable", DOMAIN, (d) => d.stateMachines[0].states.push({ id: "lost", title: "Lost", description: "Lost.", terminal: true })],
  ["an ID used twice in one collection", "ids/unique", DOMAIN, (d) => (d.types[1].fields[2].id = "title")],
  ["a CEL expression that does not type-check", "cel/type", DOMAIN, (d) => (d.types[1].invariants[1].expr = "note.title + 1 <= 120")],
  ["a CEL expression that names a field that does not exist", "cel/type", DOMAIN, (d) => (d.types[1].invariants[1].expr = "size(note.titel) <= 120")],
  ["a field of a type nobody defines", "type/unknown", DOMAIN, (d) => (d.types[1].fields[3].type = "NoteState")],
  ["an origin that names a decision the log does not have", "origin/unresolved", DOMAIN, (d) => (d.types[0].origin.ref = "D-999")],
  ["a decision origin in a file that names no log", "origin/log", DOMAIN, (d) => delete d.log],
  ["an inference from a premise that does not exist", "origin/premise", DOMAIN, (d) => (d.types[0].origin = { type: "inference", premises: ["D-003", "nowhere"] })],
  ["a documented fact without a citation", "origin/unresolved", DOMAIN, (d) => (d.types[0].origin = { type: "documentation", ref: "cite1" })],
  ["a citation without a stored snapshot", "citation/snapshot", DOMAIN, (d) => (d.citations = [{ id: "cite1", url: "https://example.org/doc", version: "1", excerpt: "x", retrieved: "2026-12-10" }])],
  ["a version range the provider is outside of", "link/version", FEATURE, (d) => (d.requires[0].version = "^2.0.0")],
  ["a requirement on an IR that does not exist", "link/unknown-ir", FEATURE, (d) => (d.requires[0].ir = "notes.nothing")],
  ["an interface snapshot that is not the provider's", "link/snapshot", FEATURE, (d) => (d.requires[0].snapshot.hash = `sha256:${"0".repeat(64)}`)],
  ["a use of something the provider does not provide", "link/not-provided", FEATURE, (d) => d.requires[0].uses.push("Notebook")],
  ["a use case without a scenario", "scenario/coverage", FEATURE, (d) => (d.scenarios = d.scenarios.filter((s: any) => !s.covers.includes("archiveNote")))],
  ["an error without a scenario", "scenario/coverage", FEATURE, (d) => (d.scenarios = d.scenarios.filter((s: any) => !s.covers.includes("NotEditable")))],
  ["a scenario the reference semantics does not pass", "scenario/fails", FEATURE, (d) => (d.scenarios[0].steps[0].expect.state = "failed")],
  ["an error without handling", "schema/required", FEATURE, (d) => delete d.errors[0].handling],
  ["a port error no use case maps", "usecase/unmapped-error", FEATURE, (d) => (d.useCases[0].steps.find((s: any) => s.call).call.errors = {})],
  ["a platform API name in the core IR", "l0/platform-name", FEATURE, (d) => (d.useCases[0].description = "Reads the notes with CoreData.")],
  ["a profile no pack lowers", "ladder/lowering", FEATURE, () => undefined],
  ["a move down the ladder without its decision", "origin/unresolved", FEATURE, (d) => (d.ladder[0].decision = "D-999")],
  ["a text key the catalog does not have", "strings/missing", FEATURE, (d) => d.strings.keys.push({ id: "unknownText", description: "Nowhere." })],
  ["a file above the context budget", "budget/size", FEATURE, (d) => (d.rationale = "x ".repeat(90000))],
  ["a port without an owner", "schema/required", PORT, (d) => delete d.owner],
  ["a port without an approval request", "schema/required", PORT, (d) => delete d.approval],
  ["a port without an implementation on a target", "port/implementation", PORT, (d) => delete d.implementations.android],
  ["a port the composition does not wire", "composition/unwired", APP, (d) => (d.wiring = [])],
  ["a file that says it is frozen without a freeze record", "freeze/record", DOMAIN, (d) => (d.status = "frozen")],
];

/** A mark on the store's first operation, with the ladder entry that says why the lower rungs do not say it. */
const marked = (mark: object) => (d: any) => {
  d.operations[0].annotations = { marks: { ios: mark } };
  d.ladder = [...(d.ladder ?? []), { element: d.operations[0].id, rung: "L3", decision: "D-004", rejected: [{ rung: "L0", reason: "The core IR says what the store does and has no vocabulary for why the platform lets it read a setting." }, { rung: "L1", reason: "No profile says it either." }, { rung: "L2", reason: "No asset says it either." }] }];
};

/** The app's facts at G2 (M16, 0143): each defect seeded into the sample with the packs of 0.3.0, and the rule that reports it. */
const MOTION = { capability: "motion", purpose: { en: "Counts your steps while you write.", it: "Conta i passi mentre scrivi." } };
const APP_DEFECTS: [string, string, (root: string) => void][] = [
  ["a capability no pack says how to declare", "app/lowering", (root) => {
    edit(root, PORT, (d) => (d.capabilities = [MOTION]));
    const pack = join(root, ".sherpa/packs/android/pack.yaml");
    writeFileSync(pack, readFileSync(pack, "utf8").replace(/\n    motion: \{[^\n]*/, ""));
  }],
  ["data that tracks a person without being linked to them", "app/lowering", (root) => edit(root, PORT, (d) => (d.data = [{ kind: "usage", leaves: true, linked: false, tracking: true }]))],
  ["a capability with no purpose", "app/purpose", (root) => edit(root, PORT, (d) => (d.capabilities = [{ capability: "motion", purpose: { en: "   ", it: "   " } }]))],
  ["a purpose missing in a language of the app", "app/purpose", (root) => edit(root, PORT, (d) => (d.capabilities = [{ capability: "motion", purpose: { en: "Counts your steps while you write." } }]))],
  ["a platform name in a purpose", "l0/platform-name", (root) => edit(root, PORT, (d) => (d.capabilities = [{ capability: "motion", purpose: { en: "Reads CMPedometer and UIKit.", it: "Legge UIKit." } }]))],
  ["an icon that is not a png asset of the composition", "app/icon", (root) => edit(root, APP, (d) => (d.app.icon = { flat: "nowhere" }))],
  ["a launch background that is no token", "app/launch", (root) => edit(root, APP, (d) => (d.app.launch = { background: "color.nowhere" }))],
  ["a mark the pack does not lower", "ladder/mark", (root) => edit(root, PORT, marked({ reasons: { userDefaults: ["ZZ99.9"] } }))],
  ["a mark of a shape the pack's schema refuses", "ladder/mark", (root) => edit(root, PORT, marked({ color: "red" }))],
];

describe("the app's facts at G2 (M16)", () => {
  it("accepts a capability with its purpose in every language, and a mark the pack lowers", () => {
    const root = sampleCopy({ real: true });
    edit(root, PORT, (d) => {
      d.capabilities = [MOTION];
      marked({ reasons: { userDefaults: ["CA92.1"] } })(d);
    });
    expect(rulesOf(root)).toEqual([]);
  });

  for (const [name, rule, change] of APP_DEFECTS) {
    it(`refuses ${name}: ${rule}`, () => {
      const root = sampleCopy({ real: true });
      change(root);
      expect(rulesOf(root)).toContain(rule);
    });
  }

  it("reads an icon's PNG header: square, large enough, the flat one opaque", async () => {
    const { png, withIcon } = await import("./support/png.js");
    const icon = (bytes: Buffer) => {
      const root = sampleCopy({ real: true });
      withIcon(root, bytes);
      return api.irCheck(root).diagnostics.filter((d) => d.ruleId === "app/icon").map((d) => d.message);
    };
    expect(icon(png(1024, 1024))).toEqual([]);
    expect(icon(png(1024, 512))).toEqual([expect.stringMatching(/1024×512; an icon is square/)]);
    expect(icon(png(512, 512))).toEqual([expect.stringMatching(/512 pixels wide; the flat icon is at least 1024/)]);
    expect(icon(png(1024, 1024, true))).toEqual([expect.stringMatching(/alpha channel; the flat icon is opaque/)]);
    expect(icon(Buffer.from("not a png at all, just some text to be long enough"))).toEqual([expect.stringMatching(/it is not a PNG/)]);
  });

  it("does not take the names of the app's targets for platform names", () => {
    const root = sampleCopy();
    edit(root, APP, (d) => (d.app.targets = ["ios", "android"]));
    expect(rulesOf(root)).not.toContain("l0/platform-name");
  });
});

describe("the deterministic layer of G2", () => {
  it("accepts the sample", () => {
    expect(api.irCheck(sampleCopy()).diagnostics).toEqual([]);
  });

  it("without packs, refuses only the use of the motion profile", () => {
    expect([...new Set(rulesOf(sampleCopy({ packs: false })))]).toEqual(["ladder/lowering"]);
  });

  for (const [name, rule, file, change] of DEFECTS) {
    it(`refuses ${name}: ${rule}`, () => {
      const root = sampleCopy({ packs: rule !== "ladder/lowering" });
      edit(root, file, change);
      expect(rulesOf(root)).toContain(rule);
    });
  }

  it("refuses a dependency cycle", () => {
    const root = sampleCopy();
    edit(root, DOMAIN, (d) => d.requires.push({ ir: "notes.feature", version: "^0.1.0", as: "feature", uses: [] }));
    expect(rulesOf(root)).toContain("link/cycle");
  });

  it("refuses an origin that names a superseded decision", () => {
    const root = sampleCopy();
    api.decisionAdd(root, "notes", "A note has an ID, a title, a body and a color.", { supersedes: "D-002", key: OWNER });
    expect(rulesOf(root)).toContain("origin/superseded");
  });

  it("fails the build when a bound asset changes, until the IR names the new hash", () => {
    const root = sampleCopy();
    appendFileSync(join(root, ".sherpa", "strings", "notes.csv"), "notes.extra,Extra,Extra\n");
    expect(rulesOf(root)).toContain("asset/hash");
    expect(api.irLink(root).changed).toEqual([FEATURE]);
    expect(rulesOf(root)).not.toContain("asset/hash");
  });

  it("refuses an excerpt that is not in its stored snapshot, and accepts one that is", () => {
    const root = sampleCopy();
    writeFileSync(join(root, "page.txt"), "A title has at most 120 characters.");
    const cite = (excerpt: string) =>
      edit(root, DOMAIN, (d) => (d.citations = [{ id: "cite1", url: "https://example.org/doc", version: "1", excerpt, retrieved: "2026-12-10", snapshot: api.sourceHash(root, "page.txt") }]));
    cite("at most 200 characters");
    expect(rulesOf(root)).toContain("citation/excerpt");
    cite("at most 120 characters");
    expect(api.irCheck(root).diagnostics.filter((d) => d.file === DOMAIN)).toEqual([]);
  });

  it("reports findings in the shape of a language server, on the line of the defect", () => {
    const root = sampleCopy();
    edit(root, DOMAIN, (d) => (d.stateMachines[0].ignored = []));
    const finding = api.irCheck(root).diagnostics.find((d) => d.ruleId === "machine/total")!;
    expect(finding).toMatchObject({ file: DOMAIN, severity: "error" });
    expect(finding.range.start.line).toBeGreaterThan(0);
    expect(finding.message).toMatch(/draft.*archive|archive.*draft/);
  });
});

describe("team rules", () => {
  const rule = (id: string, extra: Partial<Rule> = {}): Rule => ({ id, side: "spec", topic: "texts", mandatory: false, statement: "s", file: "rules.yaml", ...extra });

  it("two mandatory rules in conflict block", () => {
    expect(ruleConflicts([rule("A-1", { mandatory: true }), rule("A-2", { mandatory: true })]).map((d) => d.ruleId)).toEqual(["rules/mandatory-conflict"]);
  });

  it("two rules of the same weight in conflict block; a mandatory rule or a more specific one wins", () => {
    expect(ruleConflicts([rule("A-1"), rule("A-2")]).map((d) => d.ruleId)).toEqual(["rules/conflict"]);
    expect(ruleConflicts([rule("A-1", { mandatory: true }), rule("A-2")])).toEqual([]);
    const specific = rule("A-2", { scope: { irs: ["notes.feature"] } });
    expect(ruleConflicts([rule("A-1"), specific])).toEqual([]);
    expect(rulesFor([rule("A-1"), specific], "spec", "notes.feature").map((r) => r.id)).toEqual(["A-2"]);
    expect(rulesFor([rule("A-1"), specific], "spec", "notes.domain").map((r) => r.id)).toEqual(["A-1"]);
    expect(rulesFor([rule("A-1", { mandatory: true }), specific], "spec", "notes.feature").map((r) => r.id)).toEqual(["A-1"]);
  });

  it("a rule reaches only its side", () => {
    const ws = Workspace.load(sampleCopy());
    expect(rulesFor(ws.rules, "spec", "notes.feature").map((r) => r.id)).toEqual(["TR-1", "TR-2"]);
    expect(rulesFor(ws.rules, "code", "notes.feature", "ios").map((r) => r.id)).toEqual(["TR-3"]);
  });

  it("a conflict of mandatory rules in the project stops every gate", async () => {
    const root = sampleCopy();
    edit(root, ".sherpa/rules/spec.yaml", (d) => d.rules.push({ id: "TR-9", side: "spec", topic: "texts", mandatory: true, statement: "Texts are written in the view." }));
    expect(rulesOf(root)).toContain("rules/mandatory-conflict");
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    const refusal = /no run starts while mandatory rules conflict: .*TR-1.*TR-9/;
    await expect(api.interviewRun(session, "notes", { request: "Notes." })).rejects.toThrow(refusal);
    await expect(api.gateRun(session, "G1", "notes")).rejects.toThrow(refusal);
    await expect(api.gateRun(session, "G2", "notes.domain")).rejects.toThrow(refusal);
    await expect(api.irWrite(session, "notes")).rejects.toThrow(refusal);
    await expect(freezeAs(session, "notes.domain")).rejects.toThrow(refusal);
    expect(session.provider.calls).toEqual([]);
  });
});
