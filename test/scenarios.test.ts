import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { readLog } from "../src/core/ir/operations.js";
import { ContextRefused, contextProblems, onlyInserts, scenarioContext, toFlat, vocabularyOf } from "../src/core/spec/scenarios.js";
import { Workspace } from "../src/core/workspace.js";
import { IR, briefed, edit, freeze, sampleCopy, sampleScenarios, type Override } from "./support/stand-in.js";

const FEATURE = IR("notes.feature");

/** A scenario as the scenario writer returns it: flat, empty strings where a field does not apply. */
const flat = (id: string, steps: object[]) => ({
  id,
  title: "A note can be archived from the list",
  description: "Archiving takes the note off the list.",
  origin: "D-005",
  covers: ["archiveNote"],
  start: { entry: "main", screen: "", with: [] },
  ports: [
    { operation: "store.list", expect: [], returns: '[{"id": "n1", "title": "Milk", "body": "", "status": "saved"}]', fails: "" },
    { operation: "store.save", expect: [], returns: '{"id": "n1", "title": "Milk", "body": "", "status": "archived"}', fails: "" },
    { operation: "store.list", expect: [], returns: "[]", fails: "" },
  ],
  steps,
});
const expectStep = (state: string, extra: object = {}) => ({ send: "", with: [], screen: "NoteList", state, where: [], visible: [], hidden: [], ...extra });
const sendStep = (event: string, withs: object[] = []) => ({ send: event, with: withs, screen: "", state: "", where: [], visible: [], hidden: [] });

const writer =
  (scenarios: object[]): Override =>
  (call) =>
    call.label.startsWith("scenario.propose:") ? { label: call.label, output: { scenarios } } : undefined;

describe("the scenario writer's context", () => {
  it("holds the vocabulary of the feature and nothing of how it is built", () => {
    const ws = Workspace.load(sampleCopy());
    const file = ws.file("notes.feature")!;
    const vocabulary = JSON.stringify(vocabularyOf(ws, file));
    for (const word of ["transitions", "guard", "visibleWhen", "enabledWhen", "expr", "assign", "effects", "postconditions", "invariants"]) expect(vocabulary, word).not.toContain(`"${word}"`);
    for (const id of ["NoteList", "retryTapped", "loadError", "archiveNote", "LoadFailed", "storageFailed"]) expect(vocabulary).toContain(`"${id}"`);
    // The texts of the catalog, in the source language, and the states a screen starts in.
    expect(vocabulary).toContain("No notes yet");
    expect(vocabularyOf(ws, file)["screens"][0]).toMatchObject({ id: "NoteList", startsIn: "loading" });
    expect(contextProblems(scenarioContext(ws, file))).toEqual([]);
  });

  it("is refused before the call when it would hold a transition, a guard, a code path, a unit people own or a diff reader's output", async () => {
    expect(contextProblems("transitions:\n  - {from: a}")).toHaveLength(1);
    expect(contextProblems("- {id: x, guard: size(notes) > 0}")).toHaveLength(1);
    expect(contextProblems("see generated/ios/Sources/NotesFeature/NoteList.swift")).toHaveLength(1);
    expect(contextProblems("see native/android/NoteStore.kt")).toHaveLength(1);
    expect(contextProblems("copied in .sherpa/units/notes.feature/x.swift")).toHaveLength(1);
    expect(contextProblems("The diff reader asked: does the list scroll?")).toHaveLength(1);
    const session = await briefed(writer([]));
    await expect(api.scenarioPropose(session, "notes.feature", "Like generated/ios/Sources/NotesFeature/NoteList.swift does.")).rejects.toBeInstanceOf(ContextRefused);
    expect(session.provider.calls.some((c) => c.label.startsWith("scenario.propose:"))).toBe(false);
  });
});

describe("scenario propose", () => {
  it("adds the scenarios as a recorded operation, runs each on the draft, and refuses an ID that exists", async () => {
    const passing = flat("archiveFromList", [expectStep("loaded", { visible: ["noteRows"] }), sendStep("archiveTapped", [{ name: "note", value: '{"id": "n1", "title": "Milk", "body": "", "status": "saved"}' }]), expectStep("loaded", { where: ["isEmpty"] })]);
    const failing = { ...flat("archiveShowsNotice", [expectStep("failed")]), ports: [{ operation: "store.list", expect: [], returns: "[]", fails: "" }] };
    const long = { ...flat("too-long", [expectStep("loaded")]), title: "x".repeat(81) };
    const session = await briefed(writer([passing, failing, flat("createANote", [expectStep("loaded")]), long]));
    const result = await api.scenarioPropose(session, "notes.feature");
    expect(result.added).toEqual(["archiveFromList", "archiveShowsNotice"]);
    expect(result.refused).toEqual(["createANote: there is already a scenario with this ID", expect.stringMatching(/^too-long: \/id does not match the pattern .*; \/title must have at most 80 characters$/)]);
    expect(result.runs.find((r) => r.id === "archiveFromList")).toEqual({ id: "archiveFromList", ok: true });
    expect(result.runs.find((r) => r.id === "archiveShowsNotice")).toMatchObject({ ok: false });
    const line = readLog(session.root, FEATURE).at(-1)!;
    expect(line).toMatchObject({ role: "scenarioWriter", op: { kind: "set", by: "scenario" } });
    expect(api.irReplay(session.root, "notes.feature").ok).toBe(true);
    const added = Workspace.load(session.root).file("notes.feature")!.data["scenarios"].find((s: any) => s.id === "archiveFromList");
    expect(added).toMatchObject({ origin: { type: "decision", ref: "D-005" }, start: { entry: "main" }, steps: [{ expect: { screen: "NoteList", state: "loaded", visible: ["noteRows"] } }, { send: "archiveTapped", with: { note: expect.any(String) } }, { expect: { where: ["isEmpty"] } }] });
  });
});

describe("a scenario that stops at a call it could not foresee (0059 §9)", () => {
  const archive = [expectStep("loaded"), sendStep("archiveTapped", [{ name: "note", value: '{"id": "n1", "title": "Milk", "body": "", "status": "saved"}' }]), expectStep("loaded", { where: ["isEmpty"] })];
  // The writer did not foresee that the list loads again after an archive: two answers, three calls.
  const unforeseen = { ...flat("archiveFromList", archive), ports: flat("x", []).ports.slice(0, 2) };
  const fullPorts = flat("x", []).ports;
  const ports =
    (answer: object[]): Override =>
    (call) =>
      call.label.startsWith("scenario.propose.ports:") ? { label: call.label, output: { scenarios: [{ id: "archiveFromList", ports: answer }] } } : undefined;
  const both =
    (a: Override, b: Override): Override =>
    (call) =>
      a(call) ?? b(call);

  it("goes back to the writer once with the calls made, and keeps a repair that only adds answers", async () => {
    const session = await briefed(both(writer([unforeseen]), ports(fullPorts)));
    const result = await api.scenarioPropose(session, "notes.feature");
    expect(result.repaired).toEqual(["archiveFromList"]);
    expect(result.runs).toEqual([{ id: "archiveFromList", ok: true }]);
    const call = session.provider.calls.find((c) => c.label.startsWith("scenario.propose.ports:"))!;
    expect(JSON.stringify(call.messages)).toContain("store.list");
    expect(session.provider.calls.filter((c) => c.label.startsWith("scenario.propose.ports:"))).toHaveLength(1);
  });

  it("refuses a repair that changes, moves or removes an answer, or adds one with expect", async () => {
    const changed = [{ ...fullPorts[0]!, returns: "[]" }, fullPorts[1]!, fullPorts[2]!];
    const judging = [fullPorts[0]!, fullPorts[1]!, { ...fullPorts[2]!, expect: ["true"] }];
    for (const answer of [changed, judging, [fullPorts[1]!, fullPorts[0]!, fullPorts[2]!]]) {
      const session = await briefed(both(writer([unforeseen]), ports(answer)));
      const result = await api.scenarioPropose(session, "notes.feature");
      expect(result.repaired).toEqual([]);
      expect(result.runs[0]).toMatchObject({ id: "archiveFromList", ok: false });
    }
  });

  it("never sends back a failure of behavior, or a call to an operation the scenario never answers", async () => {
    const wrongState = flat("archiveShowsNotice", [expectStep("failed")]);
    const neverSaves = { ...flat("archiveWithoutSave", archive), ports: fullPorts.slice(0, 1) };
    const session = await briefed(both(writer([wrongState, neverSaves]), ports(fullPorts)));
    const result = await api.scenarioPropose(session, "notes.feature");
    expect(result.repaired).toEqual([]);
    expect(result.runs.every((r) => !r.ok)).toBe(true);
    expect(session.provider.calls.some((c) => c.label.startsWith("scenario.propose.ports:"))).toBe(false);
  });

  it("onlyInserts: every answer kept in order; added answers carry no expect", () => {
    const a = { operation: "s.list", returns: "[]" };
    const b = { operation: "s.save", expect: ["x"], returns: "{}" };
    expect(onlyInserts([a, b], [a, b, a])).toBe(true);
    expect(onlyInserts([a, b], [a, a, b])).toBe(true);
    expect(onlyInserts([a, b], [b, a])).toBe(false);
    expect(onlyInserts([a, b], [a])).toBe(false);
    expect(onlyInserts([a], [a, b])).toBe(false);
  });
});

describe("locked scenarios", () => {
  it("a freeze locks every scenario of a feature, and the next version may not change or remove one", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store", "notes.feature");
    const frozen = Workspace.load(session.root).frozen.get("notes.feature")![0]!;
    expect(frozen.data["scenarios"].every((s: any) => /^sha256:/.test(s.lock))).toBe(true);
    // The lock is the record of an approval, not what was approved: the frozen file still checks.
    expect((await api.gateRun(session, "G2", "notes.feature")).layers[0]!.diagnostics.map((d) => d.ruleId)).not.toContain("freeze/tampered");

    api.irBump(session.root, "notes.feature", "patch");
    const layer1 = async () => (await api.gateRun(session, "G2", "notes.feature")).layers[0]!.diagnostics.filter((d) => d.ruleId === "scenario/locked").map((d) => d.message);
    expect(await layer1()).toEqual([]);
    edit(session.root, FEATURE, (d) => (d.scenarios[0].steps[0].expect.where = ["size(notes) == 2"]));
    expect(await layer1()).toEqual([expect.stringMatching(/^the locked scenario listShowsSavedNotes was changed/)]);
    edit(session.root, FEATURE, (d) => d.scenarios.shift());
    expect(await layer1()).toEqual([expect.stringMatching(/^the locked scenario listShowsSavedNotes of 0.1.0 was removed/)]);
  });
});

describe("G0's case of the scenario writer", () => {
  it("passes a writer whose scenarios catch the defect seeded in the steps it cannot see", async () => {
    const session = await briefed();
    const result = (await api.evalRun(session, { cases: ["notes-scenario-blind"] })) as any;
    const [c] = result.cases;
    expect(c).toMatchObject({ id: "notes-scenario-blind", kind: "scenario", failed: [], refused: [], invalid: [], uncovered: [], metrics: { recall: 1, valid: 1, coverage: 1 } });
    expect(c.catches).toContain("blankTitleIsRejected");
    expect(result.summary).toMatchObject({ scenarioRecall: 1, scenarioValid: 1 });
  });

  it("fails a writer that never tries a blank title", async () => {
    const some = sampleScenarios().filter((s) => !/[Bb]lank|[Ii]nvalid/.test(String(s["id"]))).map(toFlat);
    const session = await briefed(writer(some));
    const [c] = ((await api.evalRun(session, { cases: ["notes-scenario-blind"] })) as any).cases;
    expect(c.metrics).toMatchObject({ recall: 0, valid: 1 });
    expect(c.failed).toEqual(["recall is 0 and the case asks for at least 1"]);
  });
});
