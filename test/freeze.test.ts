import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { irHash } from "../src/core/ir/link.js";
import { bumped, levelBetween } from "../src/core/ir/version.js";
import { compareVersions, satisfies } from "../src/core/util.js";
import { IR, briefed, edit, freeze, rulesOf } from "./support/stand-in.js";
import { freezeAs } from "./support/signers.js";

const ALL = ["notes.domain", "notes.note-store", "notes.feature", "notes.app"];
const DOMAIN = IR("notes.domain");
const FEATURE = IR("notes.feature");
const of = (root: string, file: string) => api.irCheck(root).diagnostics.filter((d) => d.file === file).map((d) => d.ruleId);

describe("freeze", () => {
  it("records the version, the hash and the approval, keeps a copy, and writes scenarios, vectors and views", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store", "notes.feature");
    const file = parse(readFileSync(join(session.root, FEATURE), "utf8"));
    expect(file.status).toBe("frozen");
    expect(file.frozen).toMatchObject({ hash: irHash(file), approval: expect.stringMatching(/^GL-test-/), at: "2026-12-10T10:00:00.000Z" });
    expect(readFileSync(join(session.root, ".sherpa/ir/frozen/notes.feature/0.1.0.yaml"), "utf8")).toBe(readFileSync(join(session.root, FEATURE), "utf8"));
    const vectors = JSON.parse(readFileSync(join(session.root, ".sherpa/tests/notes.feature/0.1.0/vectors.json"), "utf8"));
    expect(vectors).toMatchObject({ ir: "notes.feature", version: "0.1.0", irHash: file.frozen.hash });
    const scenario = vectors.scenarios.find((s: any) => s.id === "createANote");
    expect(scenario.records.at(-1)).toMatchObject({ screen: "NoteList", state: "loaded", viewState: { notes: [{ id: "n1", title: "Milk", body: "2 litres", status: "saved" }] } });
    expect(scenario.records.flatMap((r: any) => r.calls.map((c: any) => c.operation))).toEqual(["store.list", "store.save", "store.list"]);
    expect(parse(readFileSync(join(session.root, ".sherpa/tests/notes.feature/0.1.0/scenarios.yaml"), "utf8")).scenarios.length).toBe(12);
    expect(readFileSync(join(session.root, ".sherpa/views/notes.feature.md"), "utf8")).toContain("| feature | `notes.feature` | 0.1.0 | frozen |");
    const domain = JSON.parse(readFileSync(join(session.root, ".sherpa/tests/notes.domain/0.1.0/vectors.json"), "utf8"));
    expect(domain.machines).toContainEqual({ machine: "NoteLifecycle", state: "draft", event: "archive", outcomes: [] });
    expect(domain.machines).toContainEqual({ machine: "NoteLifecycle", state: "saved", event: "archive", outcomes: [{ transition: "putAway", to: "archived" }] });
  });

  it("is idempotent: freezing again changes nothing", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    const before = readFileSync(join(session.root, DOMAIN), "utf8");
    const { frozen } = await freezeAs(session, "notes.domain");
    expect(frozen?.version).toBe("0.1.0");
    expect(readFileSync(join(session.root, DOMAIN), "utf8")).toBe(before);
  });

  it("a frozen version is immutable: a change to the file or to its copy is refused", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    edit(session.root, DOMAIN, (d) => (d.types[1].invariants[1].expr = "size(note.title) <= 200"));
    expect(of(session.root, DOMAIN)).toEqual(["freeze/changed"]);
    edit(session.root, DOMAIN, (d) => {
      d.status = "draft";
      delete d.frozen;
    });
    expect(of(session.root, DOMAIN)).toEqual(["version/frozen"]);
    edit(session.root, ".sherpa/ir/frozen/notes.domain/0.1.0.yaml", (d) => (d.title = "Changed"));
    expect(rulesOf(session.root)).toContain("freeze/tampered");
  });

  it("the writer and the linker never touch a frozen file", async () => {
    const session = await briefed();
    await freeze(session, ...ALL);
    const before = ALL.map((id) => readFileSync(join(session.root, ".sherpa/ir/frozen", id, "0.1.0.yaml"), "utf8"));
    expect(api.irLink(session.root).changed).toEqual([]);
    const written = await api.irWrite({ ...session, runId: "again" }, "notes");
    expect(written.ok).toBe(false);
    expect([...new Set(written.diagnostics.map((d) => d.ruleId))]).toEqual(["writer/frozen"]);
    expect(ALL.map((id) => readFileSync(join(session.root, ".sherpa/ir/frozen", id, "0.1.0.yaml"), "utf8"))).toEqual(before);
  });
});

describe("versions", () => {
  it("orders and bumps semantic versions, and reads ranges", () => {
    expect([bumped("0.1.0", "patch"), bumped("0.1.3", "minor"), bumped("0.4.2", "major")]).toEqual(["0.1.1", "0.2.0", "1.0.0"]);
    expect([levelBetween("0.1.0", "0.1.1"), levelBetween("0.1.0", "0.2.0"), levelBetween("0.9.0", "1.0.0")]).toEqual(["patch", "minor", "major"]);
    expect(compareVersions("0.10.0", "0.9.0")).toBeGreaterThan(0);
    expect([satisfies("0.1.4", "^0.1.0"), satisfies("0.2.0", "^0.1.0"), satisfies("1.4.0", "^1.2.0"), satisfies("2.0.0", "^1.2.0"), satisfies("0.1.0", "0.1.0")]).toEqual([true, false, true, false, true]);
  });

  it("only a frozen version is followed by a new one", async () => {
    const session = await briefed();
    expect(() => api.irBump(session.root, "notes.domain", "patch")).toThrow(/is a draft/);
  });

  it("a patch that clarifies passes; the frozen version stays, and what depends on it still checks", async () => {
    const session = await briefed();
    await freeze(session, ...ALL);
    const bump = api.irBump(session.root, "notes.feature", "patch");
    expect(bump.version).toBe("0.1.1");
    edit(session.root, FEATURE, (d) => (d.useCases[0].description = "Reads the saved notes from the store, newest first as the store returns them."));
    expect(api.irCheck(session.root).diagnostics).toEqual([]);
    expect(existsSync(join(session.root, ".sherpa/ir/frozen/notes.feature/0.1.0.yaml"))).toBe(true);
    const gate = await api.gateRun(session, "G2", "notes.feature");
    expect(gate.layers[0]!.status).toBe("pass");
    // The behavior packet says what changed in behavior: a clarified description changes none.
    expect(gate.packet).toMatchObject({ since: "0.1.0", changes: [], unchangedScenarios: 12 });
    await freeze(session, "notes.feature");
    expect((api.status(session.root) as any).irs.find((i: any) => i.id === "notes.feature")).toMatchObject({ version: "0.1.1", status: "frozen", frozenVersions: ["0.1.0", "0.1.1"] });
  });

  it("a patch that changes behavior is refused: the vectors differ", async () => {
    const session = await briefed();
    await freeze(session, ...ALL);
    api.irBump(session.root, "notes.feature", "patch");
    edit(session.root, FEATURE, (d) => d.screens[0].viewState.fields.push({ id: "visits", type: "int", initial: "0", title: "Visits", description: "How often the list was opened." }));
    expect(of(session.root, FEATURE)).toEqual(["version/patch"]);
    expect((await api.gateRun(session, "G2", "notes.feature")).status).toBe("fail");
  });

  it("a patch or a minor version that changes what the file provides is refused", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    api.irBump(session.root, "notes.domain", "patch");
    edit(session.root, DOMAIN, (d) => (d.types[1].invariants[1].expr = "size(note.title) <= 200"));
    expect(of(session.root, DOMAIN)).toEqual(["version/patch"]);
    edit(session.root, DOMAIN, (d) => (d.version = "0.2.0"));
    expect(of(session.root, DOMAIN)).toEqual(["version/minor"]);
    edit(session.root, DOMAIN, (d) => (d.version = "1.0.0"));
    expect(of(session.root, DOMAIN)).toEqual([]);
  });

  it("a minor version may add", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    api.irBump(session.root, "notes.domain", "minor");
    edit(session.root, DOMAIN, (d) => {
      d.types.push({ id: "Tag", kind: "value", title: "Tag", description: "A word that groups notes.", origin: { type: "decision", ref: "D-001" }, fields: [{ id: "name", type: "string", title: "Name", description: "The word." }] });
      d.provides.push({ element: "Tag", kind: "type" });
    });
    expect(of(session.root, DOMAIN)).toEqual([]);
  });

  it("a version below one that is frozen is refused", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    api.irBump(session.root, "notes.domain", "minor");
    edit(session.root, DOMAIN, (d) => (d.version = "0.0.9"));
    expect(of(session.root, DOMAIN)).toEqual(["version/order"]);
  });

  it("a new version comes with an impact report; a major one sends dependents back to G2", async () => {
    const session = await briefed();
    await freeze(session, ...ALL);
    const patch = api.irBump(session.root, "notes.domain", "patch");
    expect(patch.impact.dependents.map((d) => [d.ir, d.inRange, d.action])).toEqual([
      ["notes.note-store", true, "link again and re-run its checks"],
      ["notes.feature", true, "link again and re-run its checks"],
      ["notes.app", true, "link again and re-run its checks"],
    ]);
    edit(session.root, DOMAIN, (d) => (d.version = "1.0.0"));
    const { impactOf } = await import("../src/core/ir/version.js");
    const { Workspace } = await import("../src/core/workspace.js");
    const major = impactOf(Workspace.load(session.root), "notes.domain", "0.1.0", "1.0.0");
    expect(major.level).toBe("major");
    expect(major.dependents.every((d) => d.action.startsWith("back to G2"))).toBe(true);
    expect(major.dependents.find((d) => d.ir === "notes.feature")).toMatchObject({ requires: "^0.1.0", inRange: false, status: "frozen" });
    expect(major.implementations).toEqual([{ target: "ios", path: "generated/ios", exists: false }, { target: "android", path: "generated/android", exists: false }]);
    expect(major.tests).toEqual(["notes.domain", "notes.note-store", "notes.feature", "notes.app"].map((id) => `.sherpa/tests/${id}/0.1.0`));
    expect(parse(readFileSync(join(session.root, patch.report), "utf8"))).toMatchObject({ ir: "notes.domain", from: "0.1.0", to: "0.1.1", level: "patch" });
    // The frozen dependents were checked against domain 0.1.0 and still are.
    expect(api.irCheck(session.root).diagnostics.filter((d) => d.file !== DOMAIN)).toEqual([]);
  });
});
