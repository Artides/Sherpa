import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { loadChange, type Divergence } from "../src/core/backport/change.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { groupDivergences } from "../src/core/backport/divergence.js";
import { IntentCopied } from "../src/core/backport/loop.js";
import { sequentialVerdict } from "../src/core/backport/table.js";
import { ReaderContextRefused } from "../src/core/backport/change.js";
import type { ScriptedAnswer } from "../src/core/model/scripted.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { scenarioContext } from "../src/core/spec/scenarios.js";
import { Workspace } from "../src/core/workspace.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import { fakeTools, frozenSample, type FakeTools } from "./support/code-side.js";
import { NOW, freeze } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const FEATURE = ".sherpa/ir/notes.feature.yaml";
type S = Awaited<ReturnType<typeof frozenSample>>;

/** What the models answer in a test, by the start of the label; set by each test on its copy. */
let script: Record<string, (call: ProviderCall) => ScriptedAnswer | undefined> = {};
const answering = (call: ProviderCall) => Object.entries(script).find(([prefix]) => call.label.startsWith(prefix))?.[1](call);

/** A scenario as the scenario writer answers it, flat: a save fails, then the user changes the title. */
const flat = (id: string, expect: { where: string[]; visible?: string[]; hidden?: string[] }, title = "Changing the title after a failed save clears the notice") => ({
  id,
  title,
  description: "Once the user changes the title after a failed save, the notice of the failure goes away.",
  origin: "D-006",
  covers: ["editNote", "StorageFailed"],
  start: { entry: "main", screen: "", with: [] },
  ports: [
    { operation: "store.list", expect: [], returns: '[{"id": "n1", "title": "Milk", "body": "", "status": "saved"}]', fails: "" },
    { operation: "store.save", expect: [], returns: "", fails: "Unavailable" },
  ],
  steps: [
    { send: "noteTapped", with: [{ name: "note", value: "notes[0]" }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "saveTapped", with: [], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "titleChanged", with: [{ name: "value", value: '"Milk and eggs"' }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "", with: [], screen: "NoteEdit", state: "editing", where: expect.where, visible: expect.visible ?? [], hidden: expect.hidden ?? [] },
  ],
});
const CLEARS = flat("titleChangeClearsNotice", { where: ['failure == ""'], hidden: ["saveNotice"] });
/** Says what the frozen feature already does: it passes there, so it discriminates nothing. */
const KEEPS = flat("titleChangeKeepsNotice", { where: ['failure == "StorageFailed"'], visible: ["saveNotice"] }, "Changing the title after a failed save keeps the notice");
/** The reviser's patch that makes the draft do what the new scenario says. */
const PATCH = { file: FEATURE, op: "replace", at: "screens/NoteEdit/viewState/transitions/editTitle/assign", yaml: `{title: value, failure: '""'}` };

let base: S;

/** A fresh copy of the sample generated for iOS, with its own build stand-ins. */
function copy(): S & { tools: FakeTools } {
  const root = mkdtempSync(join(tmpdir(), "sherpa-backport-test-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S & { tools: FakeTools };
}

/** The person's edit of the editor's code, as a diff: changing the title clears any failure. */
function editByHand(root: string, line = 'failure = ""'): string {
  const path = join(root, GEN, MODEL);
  const before = readFileSync(path, "utf8");
  const after = before.replace('let _ = "editTitle"\n', `let _ = "editTitle"\n${line}\n`);
  writeFileSync(path, after);
  return unifiedDiff(MODEL, before, after);
}

beforeAll(async () => {
  base = await frozenSample((call) => answering(call));
  await freeze(base, "notes.app");
  const result = await api.generateRun(base, "ios");
  if (!result.ok) throw new Error(JSON.stringify(result.irs));
}, 600_000);

/** A change opened, read and answered, with an intent, on a fresh copy. */
async function started(s: S, intent = "Once the user changes the title after a failed save, the notice of the failure goes away.") {
  const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root) }, NOW());
  const read = await api.changeRead(s, change.id);
  for (const q of read.kept) api.changeAnswer(s.root, change.id, q.id, "Yes, keep it", NOW());
  api.changeIntent(s.root, change.id, intent, { key: OWNER }, NOW());
  return change.id;
}

async function signed(s: S, id: string) {
  const packet = api.changeBehaviorPacket(s.root, id);
  expect(packet.problems).toEqual([]);
  return api.changeBehavior(s.root, id, packet.hash, OWNER, NOW());
}

describe("the diff reader (M8, 2.4 step 1)", () => {
  it("reads the diff in a context of its own and asks, in words, about the line that sets a value", async () => {
    script = {};
    const s = copy();
    const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root) }, NOW());
    expect(change).toMatchObject({ ir: "notes.feature", from: "0.1.0", files: [MODEL], status: "open", arm: "reader" });
    const read = await api.changeRead(s, change.id);
    expect(read.kept).toHaveLength(1);
    expect(read.kept[0]!.cites).toEqual([`${MODEL}:${readFileSync(join(s.root, GEN, MODEL), "utf8").split("\n").indexOf('failure = ""') + 1}`]);
    const call = s.provider.calls.filter((c) => c.label === `diff.read:${change.id}:1`).at(-1)!;
    const text = call.messages.map((m) => String(m.content)).join("\n");
    expect(text).toContain('+failure = ""');
    expect(text).toContain("notes.feature 0.1.0");
    // The blind arm: the IR and the intent, no diff and no code.
    const blind = copy();
    const other = api.changeOpen(blind.root, { target: "ios", diff: editByHand(blind.root), blind: true, given: "Tidy the editor." }, NOW());
    await api.changeRead(blind, other.id);
    const seen = blind.provider.calls.filter((c) => c.label === `diff.read:${other.id}:1`).at(-1)!.messages.map((m) => String(m.content)).join("\n");
    expect(seen).not.toContain('+failure = ""');
    expect(seen).toContain("Tidy the editor.");
  });

  it("keeps only questions in words, with options and a default among them, and at most five", async () => {
    const s = copy();
    const q = (question: string, options = ["Yes", "No"], d = "No") => ({ question, options, default: d, about: [], cites: [] });
    script = { "diff.read:": (call) => ({ label: call.label, output: { questions: [q("Is the noteTapped event meant to clear it?"), q("Should it stay?", ["Yes"], "Yes"), q("Given a note, when saved, then what?"), q("Does a failed save keep the text?", ["Yes", "No"], "Maybe"), ...Array.from({ length: 6 }, (_, i) => q(`Is the change number ${i} meant?`))] } }) };
    const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root) }, NOW());
    const read = await api.changeRead(s, change.id);
    expect(read.kept.map((k) => k.question)).toEqual(["Is the change number 0 meant?"]);
    expect(read.refused).toHaveLength(9);
    expect(read.refused.join("\n")).toMatch(/not in words \(identifier: noteTapped\)/);
    expect(read.refused.join("\n")).toMatch(/fewer than two options/);
    expect(read.refused.join("\n")).toMatch(/written as a scenario/);
    expect(read.refused.join("\n")).toMatch(/default is not one of its options/);
    expect(read.refused.join("\n")).toMatch(/more than 5 questions/);
  });
});

describe("the negative tests of M8", () => {
  it("the reader's output never reaches the scenario writer's context, nor the reviser's, whatever it is called", async () => {
    script = {};
    const s = copy();
    const id = await started(s);
    const question = loadChange(s.root, id).questions[0]!.question;
    const ws = Workspace.load(s.root);
    const file = ws.file("notes.feature")!;
    // The context as the builder makes it holds none of it; with the reader's words in the intent it is refused before any call.
    expect(scenarioContext(ws, file, loadChange(s.root, id).rounds[0]!.intent)).not.toContain(question);
    expect(() => scenarioContext(ws, file, `As was asked: ${question}`)).toThrow(ReaderContextRefused);
    // The answer stays in the record; the decision log, which the authors read, holds the intent and no question.
    const log = readFileSync(join(s.root, ".sherpa/decisions/notes.yaml"), "utf8");
    expect(log).toContain("the notice of the failure goes away");
    expect(log).not.toContain(question);
    expect(log).not.toContain("Yes, keep it");
  });

  it("an intent that takes eight words in a row from the reader is refused; one that quotes the question it answers passes, and the authors read a marker", async () => {
    script = {};
    const s = copy();
    const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root) }, NOW());
    const read = await api.changeRead(s, change.id);
    const question = read.kept[0]!.question;
    expect(() => api.changeIntent(s.root, change.id, "I mean that a value the user typed or sees changes in a way the specification does not say.", { key: OWNER }, NOW())).toThrow(IntentCopied);
    const quoted = `To "${question}" my answer is yes: the notice goes away once the title changes.`;
    const accepted = api.changeIntent(s.root, change.id, quoted, { key: OWNER }, NOW());
    expect(accepted.intent!.text).toBe(quoted);
    expect(accepted.rounds[0]!.intent).toBe("To [the question] my answer is yes: the notice goes away once the title changes.");
  });

  it("twenty divergences with one cause are one question", () => {
    const d = (i: number): Divergence => ({ scenario: `walk${String(i).padStart(2, "0")}`, step: 3, before: { screen: "NoteEdit", state: "saving" }, action: "saveFailed", fields: ["viewState.body"], expected: { viewState: { body: "" } }, observed: { viewState: { body: "today" } } });
    const groups = groupDivergences([...Array.from({ length: 20 }, (_, i) => d(i)), { ...d(99), action: "cancelTapped" }]);
    expect(groups).toHaveLength(2);
    expect(groups[0]!.divergences).toHaveLength(20);
    expect(groups[0]!.question).toMatch(/^When the user does save failed on note edit, while it is saving, the code gives “today” as the value body; by the approved intent it should give “” \(seen in 20 runs\)\. Which holds\?$/);
  });

  it("a scenario that passes on the last frozen IR is not discriminating and is left out of the draft", async () => {
    const s = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS, KEEPS] } }) };
    const id = await started(s);
    const result = await api.changeScenarios(s, id);
    expect(result).toMatchObject({ added: ["titleChangeClearsNotice"], dropped: ["titleChangeKeepsNotice"], status: "scenarios" });
    const draft = Workspace.load(s.root).file("notes.feature")!;
    expect(draft.version).toBe("0.2.0");
    expect(draft.data["scenarios"].map((x: any) => x.id)).toContain("titleChangeClearsNotice");
    expect(draft.data["scenarios"].map((x: any) => x.id)).not.toContain("titleChangeKeepsNotice");
    expect(api.irReplay(s.root, "notes.feature").ok).toBe(true);
    // Nothing discriminates: no draft is opened at all.
    const t = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [KEEPS] } }) };
    const other = await started(t);
    expect(await api.changeScenarios(t, other)).toMatchObject({ added: [], dropped: ["titleChangeKeepsNotice"], status: "behavior" });
    expect(Workspace.load(t.root).file("notes.feature")!.data["status"]).toBe("frozen");
  });

  it("a revise that changes a scenario signed in Behavior fails G2 layer 1 with scenario/locked", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH, { file: FEATURE, op: "replace", at: "scenarios/titleChangeClearsNotice/title", yaml: "Another title" }] } }),
    };
    const id = await started(s);
    await api.changeScenarios(s, id);
    const round = await signed(s, id);
    expect(round.behavior).toMatchObject({ by: "sample-developer", scenarios: ["titleChangeClearsNotice"] });
    await api.changeRevise(s, id);
    const g2 = await api.gateRun(s, "G2", "notes.feature");
    expect(g2.layers[0]!.diagnostics.filter((d) => d.ruleId === "scenario/locked").map((d) => d.message)).toEqual(["the scenario titleChangeClearsNotice was changed after a person signed it in a Behavior packet"]);
  });

  it("an intent the code contradicts gives no patch: C2 fails, the divergence is a question, and the draft is not frozen", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    const id = await started(s);
    await api.changeScenarios(s, id);
    await signed(s, id);
    await api.changeRevise(s, id);
    // The code keeps the body: what the hand edit does is not what the intent says.
    s.tools.observed = (_target, line) => (line.scenario === "titleChangeClearsNotice" && line.observed.viewState?.title === "Milk and eggs" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "StorageFailed" } } } : line);
    const change = await api.changeCheck(s, id, s.tools.exec);
    expect(change.status).toBe("disagree");
    expect(change.rounds[0]!.check!.c2).toEqual({ passed: [], failed: ["titleChangeClearsNotice"] });
    expect(change.questions.filter((q) => q.by === "divergence").map((q) => q.default)).toEqual(["The intent is right: the code has a bug, which the expert fixes"]);
    // The change holds its draft (S1-09): only its own Result freezes it.
    await expect(api.irFreeze(s, "notes.feature")).rejects.toThrow(/notes\.feature is held by the change CH-1, which is disagree/);
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("draft");
  });

  it("past the questions a change takes, or its rounds, an exception packet in words waits for an owner", async () => {
    const s = copy();
    const five = Array.from({ length: 5 }, (_, i) => ({ question: `Is change number ${i} what you mean?`, options: ["Yes", "No"], default: "No", about: [], cites: [] }));
    script = { "diff.read:": (call) => ({ label: call.label, output: { questions: five } }) };
    const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root) }, NOW());
    await api.changeRead(s, change.id);
    await api.changeRead(s, change.id);
    const stopped = loadChange(s.root, change.id);
    expect(stopped.status).toBe("exception");
    expect(stopped.exception!.reasons).toEqual(["10 questions were asked in this change, more than the 8 the loop takes (2.4)."]);
    expect(stopped.exception!.packet).toContain("If nobody decides, nothing is frozen");
    expect(api.changeDecide(s.root, change.id, "close", OWNER, NOW())).toMatchObject({ status: "closed", exception: { decided: { choice: "close", by: "sample-developer" } } });

    // Rounds: one allowed here; a divergence the person settles with "the code is right" asks for a second.
    const t = copy();
    script = {};
    const config = join(t.root, ".sherpa/config.yaml");
    writeFileSync(config, readFileSync(config, "utf8").replace("limits:\n", "limits:\n  changeRounds: 1\n"));
    const other = api.changeOpen(t.root, { target: "ios", diff: editByHand(t.root) }, NOW());
    api.changeIntent(t.root, other.id, "Nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    t.tools.observed = (_target, line) => (line.scenario === "saveFailsThenSucceeds" && line.observed.viewState?.failure === "StorageFailed" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "" } } } : line);
    const checked = await api.changeCheck(t, other.id, t.tools.exec);
    expect(checked.status).toBe("diverged");
    const q = checked.questions.find((x) => x.by === "divergence")!;
    expect(api.changeResolve(t.root, other.id, q.id, "code", NOW()).status).toBe("intent");
    expect(() => api.changeIntent(t.root, other.id, "After a failed save the body is emptied.", { key: OWNER }, NOW())).toThrow(/rounds/);
    expect(loadChange(t.root, other.id)).toMatchObject({ status: "exception", exception: { reasons: ["The change has had 1 rounds, the most the loop takes (2.4)."] } });
  });
});

describe("the loop of 2.4, to the end", () => {
  it("backports a change: scenarios from the intent, Behavior signed, the draft revised, the code agrees, G2 freezes it", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    const id = await started(s);
    await api.changeScenarios(s, id);
    await signed(s, id);
    await api.changeRevise(s, id);
    const change = await api.changeCheck(s, id, s.tools.exec);
    expect(change.status).toBe("ready");
    expect(change.rounds[0]!.check).toMatchObject({ c1: { discriminating: ["titleChangeClearsNotice"], notDiscriminating: [] }, c2: { failed: [] }, c3: { failed: [] }, walks: { failed: [] } });
    expect(change.rounds[0]!.check!.c3.passed.length).toBeGreaterThan(5);
    expect(change.rounds[0]!.check!.walks.passed).toBeGreaterThan(0);
    // The checks ran on a copy: the project's tree and oracles are as they were.
    expect(existsSync(join(s.root, ".sherpa/tests/notes.feature/0.2.0"))).toBe(false);
    // The stand-in's probe reads the sample it was made on; on this copy it predicts from the copy's draft.
    script["g2.probe:"] = (call) => {
      const ws = Workspace.load(s.root);
      const predictions = runScenarios(ws, ws.file("notes.feature")!).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
      return { label: call.label, output: { guesses: [], predictions } };
    };
    // The change holds its draft until its Result (S1-09): the Result freezes it, and applies the code.
    await api.changeResult(s, id, (await api.changeResultPacket(s, id)).hash, { key: OWNER });
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("frozen");
    // Every call of the change was made under its ID, so its cost is the run log of that ID.
    const table = api.e1Table(s.root);
    expect(table.rows[0]).toMatchObject({ change: id, status: "result", codeHolds: true, irFaithful: null, faithful: null, rounds: 1, proposals: 1, revisions: 1, decisions: 1, interactions: 1 });
    expect(table.rows[0]!.calls).toBeGreaterThan(0);
    expect(readFileSync(join(s.root, ".sherpa/reports/e1.md"), "utf8")).toContain(`| ${id} | reader |`);
    // The integrator's measures complete the row: an expectation held aside, transcribed and run on the frozen IR, and the cold target.
    script = { "expect.transcribe:": (call) => ({ label: call.label, output: { scenarios: [flat("heldAside", { where: ['failure == ""'] })] } }) };
    const transcribed = await api.expectTranscribe(s, "notes.feature", "Given a failed save, when the user changes the title, then no notice is shown.");
    const context = s.provider.calls.filter((c) => c.label.startsWith("expect.transcribe:")).at(-1)!.messages.map((m) => String(m.content)).join("\n");
    expect(context).not.toContain("The approved brief");
    expect(api.expectCheck(s.root, "notes.feature", transcribed.scenarios).results).toEqual([{ id: "heldAside", ok: true }]);
    mkdirSync(join(s.root, ".sherpa/changes", id), { recursive: true });
    writeFileSync(join(s.root, ".sherpa/changes", id, "measures.yaml"), stringify({ intent: "curated", class: "behavior", expectations: { passed: 1, total: 1, inexpressible: 0 }, cold: true, portingMinutes: 40, humanMinutes: 6 }));
    expect(api.e1Table(s.root).rows[0]).toMatchObject({ faithful: true, class: "behavior", humanMinutes: 6, portingMinutes: 40 });
  });

  it("a refactor that changes nothing a user sees closes as behavior-neutral, with no IR operation", async () => {
    const s = copy();
    script = {};
    const before = readFileSync(join(s.root, FEATURE), "utf8");
    const change = api.changeOpen(s.root, { target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    const checked = await api.changeCheck(s, change.id, s.tools.exec);
    expect(checked).toMatchObject({ status: "neutral", outcome: expect.stringMatching(/^behavior-neutral/) });
    expect(readFileSync(join(s.root, FEATURE), "utf8")).toBe(before);
  });
});

describe("the reading of E1 (4.2)", () => {
  it("the sequential rule, declared before", () => {
    expect([4, 5, 8, 9].map((n) => sequentialVerdict(n, 10))).toEqual(["no-go", "ten more", "ten more", "go"]);
    expect([11, 12, 14, 15].map((n) => sequentialVerdict(n, 20))).toEqual(["no-go", "owner decides", "owner decides", "go"]);
  });
});

describe("G0's case of the diff reader (0061)", () => {
  it("scores the reader by labels a program computes: it asked, it cited the undeclared hunk, it wrote no scenario", async () => {
    script = {};
    const s = copy();
    const c = parse(readFileSync(join(__dirname, "..", "evals", "cases", "notes-diff-questions.yaml"), "utf8"));
    // The stand-in's generated files are stubs: the seed is a line of its own, the undeclared hunk the same assignment.
    c.change.edits = [{ hunk: "titleCleared", find: 'let _ = "reportSaveFailure"\n', replace: 'let _ = "reportSaveFailure"\ntitle = ""\n' }];
    const dir = join(s.root, ".sherpa/evals/cases");
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "notes-diff-questions.yaml"), stringify(c));
    const result = (await api.evalRun(s, { projectOnly: true })) as any;
    const got = result.cases.find((x: any) => x.id === "notes-diff-questions");
    expect(got.failed).toEqual([]);
    expect(got.found).toEqual(["advisory asked", "advisory cites:titleCleared"]);
    expect(got.metrics).toMatchObject({ recall: 1, agreement: 1, falseAlarms: 0 });
    expect(result.summary.diffRecall).toBe(1);
  });
});
