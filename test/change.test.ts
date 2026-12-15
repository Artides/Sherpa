import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { loadApprovals } from "../src/core/gates/approvals.js";
import { loadVerdicts } from "../src/core/gates/verdicts.js";
import { findingDecisions } from "../src/core/gates/findings.js";
import { loadChange } from "../src/core/backport/change.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { ChangeBehind, ChangeCancelled } from "../src/core/change/change.js";
import { ChangeStopped } from "../src/core/backport/loop.js";
import { resultHash } from "../src/core/change/result.js";
import type { ScriptedAnswer } from "../src/core/model/scripted.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import { Workspace } from "../src/core/workspace.js";
import { METHODS, RpcServer } from "../src/server/rpc.js";
import { flowAnswer, flowConfirm, flowGreenLight, flowNext, flowStart, flowStatus } from "../src/core/flow/flow.js";
import { drive, expectOneApproval } from "./support/flow.js";
import { irHash } from "../src/core/ir/link.js";
import { parse, stringify } from "yaml";
import { fakeTools, frozenSample, type FakeTools } from "./support/code-side.js";
import { NOW, freeze } from "./support/stand-in.js";
import { OWNER, STRANGER, approveAs, freezeAs } from "./support/signers.js";

/**
 * M13, the Change (0110–0114): a Change from a hand edit to G4 on both targets with two signed decisions, the token and
 * platform-only outcomes, Verify, the base and `behind`, cancellation, and the three numbers per Change.
 */

const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const TOKENS = "Sources/NotesFeature/MotionTokens.swift";
const FEATURE = ".sherpa/ir/notes.feature.yaml";
type S = Awaited<ReturnType<typeof frozenSample>>;

let script: Record<string, (call: ProviderCall) => ScriptedAnswer | undefined> = {};
const answering = (call: ProviderCall) => Object.entries(script).find(([prefix]) => call.label.startsWith(prefix))?.[1](call);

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
const PATCH = { file: FEATURE, op: "replace", at: "screens/NoteEdit/viewState/transitions/editTitle/assign", yaml: `{title: value, failure: '""'}` };

let base: S;

/** A fresh copy of the sample, frozen to its app, generated on both targets, every G3 approved: an app at G4. */
function copy(): S & { tools: FakeTools } {
  const root = mkdtempSync(join(tmpdir(), "sherpa-change-test-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S & { tools: FakeTools };
}

function editByHand(root: string, line = 'failure = ""'): string {
  const path = join(root, GEN, MODEL);
  const before = readFileSync(path, "utf8");
  const after = before.replace('let _ = "editTitle"\n', `let _ = "editTitle"\n${line}\n`);
  writeFileSync(path, after);
  return unifiedDiff(MODEL, before, after);
}

/** The person makes the move from the list to the editor shorter on iOS: 300 ms become 250 ms. */
function editToken(root: string): string {
  const path = join(root, GEN, TOKENS);
  const before = readFileSync(path, "utf8");
  const after = before.replace("duration: 0.3)", "duration: 0.25)");
  if (after === before) throw new Error(`the token line is not in ${TOKENS}:\n${before}`);
  writeFileSync(path, after);
  return unifiedDiff(TOKENS, before, after);
}

/** The stand-in's probe reads the sample it was made on; on a copy it predicts from the copy's draft. */
function probeOn(s: S): void {
  script["g2.probe:"] = (call) => {
    const ws = Workspace.load(s.root);
    const file = ws.file(call.label.split(":")[1]!)!;
    const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
    return { label: call.label, output: { guesses: [], predictions } };
  };
}

function git(root: string, ...args: string[]): string {
  return execFileSync("git", ["-c", "user.name=test", "-c", "user.email=test@localhost", ...args], { cwd: root, encoding: "utf8" }).trim();
}

beforeAll(async () => {
  base = await frozenSample((call) => answering(call));
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(base, "G3", `${ir}@${target}`);
  const g4 = await api.gateRun(base, "G4", "notes.app");
  if (g4.status !== "pass") throw new Error(`the base is not at G4: ${JSON.stringify(g4.layers.map((l) => [l.name, l.status]))}`);
}, 900_000);

/** A code Change through M8's loop to `ready`: read, answers, intent, scenarios, Behavior, revise, checks. */
async function backported(s: S & { tools: FakeTools }) {
  script = {
    "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
    "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
  };
  probeOn(s);
  const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root) }, NOW());
  expect(change).toMatchObject({ mode: "code", route: "backport", status: "open" });
  const read = await api.changeRead(s, change.id);
  for (const q of read.kept) api.changeAnswer(s.root, change.id, q.id, "Yes, keep it", NOW());
  api.changeIntent(s.root, change.id, "Once the user changes the title after a failed save, the notice of the failure goes away.", { key: OWNER }, NOW());
  await api.changeScenarios(s, change.id);
  const packet = api.changeBehaviorPacket(s.root, change.id);
  api.changeBehavior(s.root, change.id, packet.hash, OWNER, NOW());
  return change.id;
}

describe("the negative tests of M13", () => {
  it("a backport before its checks is refused: no Result packet, no Result, no freeze", async () => {
    const s = copy();
    const id = await backported(s);
    await api.changeRevise(s, id);
    expect(loadChange(s.root, id).status).toBe("revised");
    await expect(api.changeResultPacket(s, id)).rejects.toThrow(/checks on the code/);
    await expect(api.changeGreenLight(s, id, "sha256:none", { key: OWNER })).rejects.toThrow(/checks on the code/);
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("draft");
    expect(existsSync(join(s.root, ".sherpa/approvals")) && readdirSync(join(s.root, ".sherpa/approvals")).some((n) => n.startsWith("G2-notes.feature-") && readFileSync(join(s.root, ".sherpa/approvals", n), "utf8").includes("0.2.0"))).toBe(false);
  });

  it("a failed C2 blocks: the Change disagrees, and neither Result nor freeze goes on", async () => {
    const s = copy();
    const id = await backported(s);
    await api.changeRevise(s, id);
    s.tools.observed = (_target, line) => (line.scenario === "titleChangeClearsNotice" && line.observed.viewState?.title === "Milk and eggs" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "StorageFailed" } } } : line);
    const checked = await api.changeCheck(s, id, s.tools.exec);
    expect(checked.status).toBe("disagree");
    await expect(api.changeResultPacket(s, id)).rejects.toThrow(/disagree/);
    await expect(freezeAs(s, "notes.feature")).rejects.toThrow(/disagree/);
  });

  it("ready is refused while G4 fails, and the Change stays where it was", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    const packet = await api.changeResultPacket(s, change.id);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    // The targets now observe a step differently: G4's parity fails.
    s.tools.observed = (target, line) => (target === "android" && line.scenario === "blankTitleIsRejected" && line.observed.viewState?.failure === "ValidationFailed" ? { ...line, observed: { ...line.observed, viewState: { ...line.observed.viewState, failure: "" } } } : line);
    await expect(api.changeReady(s, change.id)).rejects.toThrow(/G4 on notes.app is fail/);
    expect(loadChange(s.root, change.id).status).toBe("result");
  });

  it("a base that moved makes the Change behind: its decisions no longer count, and every step but rebase refuses", async () => {
    const s = copy();
    git(s.root, "init", "-q", "-b", "main");
    git(s.root, "add", "-A");
    git(s.root, "commit", "-qm", "base");
    const id = await (async () => {
      script = {
        "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
        "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      };
      const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root), branch: true }, NOW());
      expect(change.branch).toBe(`change/${change.id}`);
      expect(change.base).toMatchObject({ branch: "main", commit: expect.stringMatching(/^[0-9a-f]{40}$/) });
      expect(git(s.root, "rev-parse", "--abbrev-ref", "HEAD")).toBe(`change/${change.id}`);
      api.changeIntent(s.root, change.id, "Once the user changes the title after a failed save, the notice of the failure goes away.", { key: OWNER }, NOW());
      await api.changeScenarios(s, change.id);
      api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, OWNER, NOW());
      return change.id;
    })();
    // The scenarios confirmed: an answer, not a decision (0183).
    expect(api.changeCount(s.root, id)).toMatchObject({ decisions: 0, interactions: 1 });
    // Someone else lands work on the base branch.
    git(s.root, "stash", "-u", "-q");
    git(s.root, "checkout", "-q", "main");
    writeFileSync(join(s.root, "NOTE.md"), "another change landed\n");
    git(s.root, "add", "NOTE.md");
    git(s.root, "commit", "-qm", "another change");
    git(s.root, "checkout", "-q", `change/${id}`);
    git(s.root, "stash", "pop", "-q");
    // A read says it and records nothing (S1-03); the next step records it.
    const seen = api.changeStatus(s.root, id, NOW());
    expect(seen.behind).toMatch(/main moved/);
    expect(seen.change.status).not.toBe("behind");
    await expect(api.changeRevise(s, id)).rejects.toThrow(ChangeBehind);
    const status = api.changeStatus(s.root, id, NOW());
    expect(status.change.status).toBe("behind");
    expect(status.behind).toMatch(/main moved/);
    expect(status.change.voided!.map((v) => v.what)).toEqual(["behavior of round 1"]);
    expect(api.changeCount(s.root, id).interactions).toBe(0);
    await expect(api.changeResultPacket(s, id)).rejects.toThrow(ChangeBehind);
    // A rebase takes it back to the decision it lost.
    const rebased = api.changeRebase(s.root, id, NOW());
    expect(rebased).toMatchObject({ status: "scenarios" });
    api.changeBehavior(s.root, id, api.changeBehaviorPacket(s.root, id).hash, OWNER, NOW());
    expect(api.changeCount(s.root, id).interactions).toBe(1);
  });

  it("the green light a flow gave is void once the base moves, and comes back only with a new one", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    const packet = await api.changeResultPacket(s, change.id);
    const done = await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    expect(done.result!.approvals).toEqual([`GL-${change.id}-1`]);
    // Another IR is frozen under the Change, by a version the Change did not make.
    const frozenDir = join(s.root, ".sherpa/ir/frozen/notes.domain");
    const other = parse(readFileSync(join(frozenDir, "0.1.0.yaml"), "utf8")) as Record<string, unknown> & { frozen: { hash: string } };
    other["version"] = "0.1.1";
    other.frozen.hash = irHash(other);
    writeFileSync(join(frozenDir, "0.1.1.yaml"), stringify(other));
    // The next step records it (a read does not, S1-03).
    await expect(api.changeReady(s, change.id)).rejects.toThrow(ChangeBehind);
    const status = api.changeStatus(s.root, change.id, NOW());
    expect(status.change.status).toBe("behind");
    expect(status.behind).toMatch(/notes.domain@0.1.1/);
    expect(status.change.voided!.at(-1)).toMatchObject({ what: "result", approvals: done.result!.approvals });
    for (const a of done.result!.approvals) expect(existsSync(join(s.root, ".sherpa/approvals", `${a}.yaml`))).toBe(false);
  });

  it("a platform-only outcome without a signature that holds is refused, and nothing is kept", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("neutral");
    const packet = await api.changeResultPacket(s, change.id, { fate: "platform-only", reason: "neutral" });
    await expect(api.changeGreenLight(s, change.id, packet.hash, { fate: "platform-only", reason: "neutral", key: STRANGER })).rejects.toThrow(/not in the approvers file/);
    expect(api.handStatus(s.root).records).toEqual([]);
    expect(loadChange(s.root, change.id).result).toBeUndefined();
    // A green light whose signature was taken away does not count, and ready refuses it.
    await api.changeGreenLight(s, change.id, packet.hash, { fate: "platform-only", reason: "neutral", key: OWNER });
    const path = join(s.root, ".sherpa/approvals", `GL-${change.id}-1.yaml`);
    writeFileSync(path, readFileSync(path, "utf8").replace(/^signature: .*$/m, "signature: forged"));
    expect(api.changeCount(s.root, change.id).decisions).toBe(0);
    await expect(api.changeReady(s, change.id)).rejects.toThrow(/green light of .* does not hold/);
  });
});

describe("a code-driven Change, from a hand edit to G4 on both targets (M13)", () => {
  it("backports the edit with one decision: its scenarios confirmed, then one green light that freezes, regenerates and runs G3 (0183)", async () => {
    const s = copy();
    const events: any[] = [];
    const session = { ...s, onEvent: (e: any) => events.push(e) };
    const id = await backported(s);
    await api.changeRevise(s, id);
    expect((await api.changeCheck(s, id, s.tools.exec)).status).toBe("ready");
    const verify = await api.changeVerify(session, id);
    expect(verify).toMatchObject({ ok: true, blocking: [] });
    const packet = await api.changeResultPacket(session, id);
    expect(packet.problems).toEqual([]);
    expect(packet.text).toMatch(/## What the green light does/);
    expect(packet.text).toMatch(/The specification is frozen/);
    expect(packet.text).toMatch(/both targets/i);
    // The person's file is the model's starting point (S1-06): its unit is one the specification changed.
    expect(packet.result.fates).toEqual([{ path: MODEL, fate: "start" }]);
    expect(packet.text).toMatch(/is absorbed: its file is written again from the specification, starting from what you wrote/);
    expect(packet.text.indexOf("## What the change does")).toBeLessThan(packet.text.indexOf("## The policy"));
    // Nothing of the project changed while the packet was made: it was staged in a copy.
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("draft");
    expect(events.some((e) => e.event === "progress" && e.change === id)).toBe(true);
    const done = await api.changeGreenLight(session, id, packet.hash, { key: OWNER });
    expect(done.status).toBe("result");
    expect(done.result).toMatchObject({ fate: "absorbed", applied: true, frozen: ["notes.feature@0.2.0", "notes.app@0.2.0"] });
    // One green light names the feature and the app; G3's program verdicts cover every IR whose code changed on both targets.
    expect(done.result!.approvals).toEqual([`GL-${id}-1`]);
    expect(loadApprovals(s.root).find((a) => a.id === `GL-${id}-1`)!.irs!.map((x) => `${x.ir}@${x.version}`)).toEqual(["notes.feature@0.2.0", "notes.app@0.2.0"]);
    expect(done.result!.verdicts!.length).toBeGreaterThanOrEqual(4);
    const ready = await api.changeReady(session, id);
    expect(ready.change.status).toBe("done");
    expectOneApproval(s.root, id);
    expect(ready.g4.map((g) => [g.artifact, g.status])).toEqual([["notes.app", "pass"]]);
    const count = api.changeCount(s.root, id);
    expect(count).toMatchObject({ decisions: 1 });
    expect(count.interactions).toBeLessThanOrEqual(8);
    // The three numbers of the Change.
    const cost = api.changeCost(s.root, id);
    expect(cost.costUsd).toBeGreaterThanOrEqual(0);
    expect(cost.machineMinutes).toBeGreaterThan(0);
    expect(cost.people).toMatchObject({ decisions: 1 });
    expect(api.metrics(s.root, id)).toMatchObject({ change: { id, decisions: 1 } });
    // No model was called twice for the same thing: what the staging wrote, the application found in the caches.
    const implementCalls = s.provider.calls.filter((c) => c.label.startsWith("implement:"));
    expect(new Set(implementCalls.map((c) => c.label)).size).toBe(implementCalls.length);
    expect(api.driftCheck(s.root).ok).toBe(true);
  });

  it("a token Change reaches G4 on both targets with one decision and no IR operation", async () => {
    const s = copy();
    script = {};
    const ir = readFileSync(join(s.root, FEATURE), "utf8");
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect(change).toMatchObject({ route: "token", status: "token" });
    expect(change.token!.edits).toEqual([{ token: "motion.transition.listToEdit", before: { duration: { value: 300, unit: "ms" } }, after: { duration: { value: 250, unit: "ms" } } }]);
    expect(change.ladder![0]).toMatchObject({ rung: "token", outcome: "taken" });
    const packet = await api.changeResultPacket(s, change.id);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    // The other platform follows: Android's constant is now 250 ms.
    const kotlin = readFileSync(join(s.root, "generated/android/notes-feature/src/main/kotlin/generated/notes/feature/MotionTokens.kt"), "utf8");
    expect(kotlin).toContain("durationMillis = 250");
    const ready = await api.changeReady(s, change.id);
    expect(ready.change.status).toBe("done");
    expectOneApproval(s.root, change.id);
    expect(readFileSync(join(s.root, FEATURE), "utf8")).toBe(ir);
    expect(api.changeCount(s.root, change.id)).toMatchObject({ decisions: 1, interactions: 0 });
  });

  it("an edit that is not a token's value is no token, and goes to the loop", () => {
    const s = copy();
    const path = join(s.root, GEN, TOKENS);
    const before = readFileSync(path, "utf8");
    const after = before.replace("public enum MotionTokens {", "public enum MotionTokens {\n  public static let extra = 1");
    writeFileSync(path, after);
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: unifiedDiff(TOKENS, before, after) }, NOW());
    expect(change.route).toBe("backport");
    expect(change.ladder![0]).toMatchObject({ rung: "token", outcome: "refused" });
  });

  it("a platform-only Change reaches G4 without touching the IR, with the signed record of the code kept", async () => {
    const s = copy();
    script = {};
    const ir = readFileSync(join(s.root, FEATURE), "utf8");
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    await api.changeCheck(s, change.id, s.tools.exec);
    const packet = await api.changeResultPacket(s, change.id, { fate: "platform-only", reason: "neutral" });
    expect(packet.text).toMatch(/only on ios/);
    const result = await api.changeGreenLight(s, change.id, packet.hash, { fate: "platform-only", reason: "neutral", key: OWNER });
    expect(result.route).toBe("platform-only");
    expect(api.handStatus(s.root).records).toMatchObject([{ path: MODEL, rung: "unit", reason: "neutral", target: "ios" }]);
    const ready = await api.changeReady(s, change.id);
    expect(ready.change.status).toBe("done");
    expectOneApproval(s.root, change.id);
    expect(readFileSync(join(s.root, FEATURE), "utf8")).toBe(ir);
    expect(api.changeCount(s.root, change.id).decisions).toBe(1);
  });
});

describe("Spec mode, Verify, cancellation", () => {
  it("a Spec Change: intent, scenarios, Behavior, revise, Verify, Result, G4", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const change = api.changeStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    expect(change).toMatchObject({ mode: "spec", files: [], status: "open" });
    api.changeIntent(s.root, change.id, "Once the user changes the title after a failed save, the notice of the failure goes away.", { key: OWNER }, NOW());
    await api.changeScenarios(s, change.id);
    api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, OWNER, NOW());
    await expect(api.changeResultPacket(s, change.id)).rejects.toThrow(/Verify/);
    await api.changeRevise(s, change.id);
    const verify = await api.changeVerify(s, change.id);
    expect(verify.ok).toBe(true);
    expect(loadChange(s.root, change.id).status).toBe("ready");
    const packet = await api.changeResultPacket(s, change.id);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    expect((await api.changeReady(s, change.id)).change.status).toBe("done");
    expectOneApproval(s.root, change.id);
  });

  it("Verify blocks on what a program finds, and only lists what the judges say", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [] } }),
    };
    probeOn(s);
    const change = api.changeStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    api.changeIntent(s.root, change.id, "Once the user changes the title after a failed save, the notice of the failure goes away.", { key: OWNER }, NOW());
    await api.changeScenarios(s, change.id);
    api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, OWNER, NOW());
    await api.changeRevise(s, change.id);
    // The reviser changed nothing: the new scenario fails on the draft, which a program sees.
    const verify = await api.changeVerify(s, change.id);
    expect(verify.ok).toBe(false);
    expect(verify.blocking.map((b) => b.check)).toContain("scenario/fails");
    expect(loadChange(s.root, change.id).status).not.toBe("ready");
  });

  it("Verify says a guess is not verified: it blocks the freeze, but no program checked its evidence (S0-11, J-19)", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const predictions = script["g2.probe:"]!;
    // A guess at an element no file has: blocking (a question for a person), its evidence unchecked by any program.
    script["g2.probe:"] = (call) => {
      const answer = predictions(call) as { label: string; output: { guesses: unknown[]; predictions: unknown[] } };
      return { ...answer, output: { ...answer.output, guesses: [{ element: "nowhereInTheFiles", checked: "the file", question: "What does it mean?", observable: "two behaviors", blocking: true }] } };
    };
    const change = api.changeStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    api.changeIntent(s.root, change.id, "Once the user changes the title after a failed save, the notice of the failure goes away.", { key: OWNER }, NOW());
    await api.changeScenarios(s, change.id);
    api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, OWNER, NOW());
    await api.changeRevise(s, change.id);
    const verify = await api.changeVerify(s, change.id);
    const guess = verify.advisory.find((a) => a.id === "g2.guess:nowhereInTheFiles");
    expect(guess).toMatchObject({ severity: "blocking", verified: false });
  });

  it("a cancelled step stops between its parts and leaves the Change at the last step done", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    const controller = new AbortController();
    const progress: any[] = [];
    const session = { ...s, signal: controller.signal, onProgress: (p: any) => { progress.push(p); if (p.step === "generate") controller.abort(); } };
    await expect(api.changeResultPacket(session, change.id)).rejects.toThrow(ChangeCancelled);
    expect(progress[0]).toMatchObject({ change: change.id, step: expect.any(String), done: 0 });
    expect(loadChange(s.root, change.id).status).toBe("token");
  });
});

describe("the two flows on an app at G4 (0170)", () => {
  const INTENT = "Once the user changes the title after a failed save, the notice of the failure goes away.";

  it("flow A from a typed intent: Behavior, then one Result; the IDE loop is status and next", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    expect(started).toMatchObject({ mode: "spec", entry: "intent", status: "intent" });
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ flow: "A", phase: "ir", next: "scenarios" });
    const { phases, acts, last } = await drive(s, started.id);
    expect(phases).toEqual(["ir", "g2", "green-light", "g4", "done"]);
    expect(acts).toEqual(["confirm scenarios", "evaluator", "green-light"]);
    // One decision, the green light; the scenarios confirmed are an answer (0183), and so is each thing the evaluator asked (0188).
    expect(last.count).toMatchObject({ decisions: 1, interactions: 1 + last.change.questions.filter((q) => q.by === "evaluator").length });
  });

  it("flow A on drafts (no person edits the IR since S1-18; here a test makes the draft): Verify, one Result and G4", async () => {
    const s = copy();
    script = {};
    probeOn(s);
    api.irBump(s.root, "notes.feature", "minor");
    // A frozen file is not edited; the draft is, with the engine's operations (no method or command reaches them).
    const edited = api.irEdit(s.root, "notes.feature", [{ op: "replace", at: PATCH.at, yaml: PATCH.yaml }], NOW());
    expect(edited).toMatchObject({ applied: 1, refused: [] });
    expect(api.irEdit(s.root, "notes.feature", [{ op: "replace", at: "screens/Nowhere/viewState", yaml: "{}" }], NOW()).applied).toBe(0);
    expect(api.irReplay(s.root, "notes.feature").ok).toBe(true);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    expect(started).toMatchObject({ mode: "spec", entry: "drafts", status: "revised", from: "0.1.0" });
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ phase: "g2", next: "verify", waiting: null });
    const { phases, acts, last } = await drive(s, started.id);
    expect(phases).toEqual(["g2", "green-light", "g4", "done"]);
    expect(acts).toEqual(["evaluator", "green-light"]);
    expect(last.count.decisions).toBe(1);
    expectOneApproval(s.root, started.id);
    expect(Workspace.load(s.root).file("notes.feature")!.version).toBe("0.2.0");
  });

  const SAID = "The user lists, creates, edits and archives short text notes (decision D-001).";

  /**
   * A draft of notes.feature that a judge of G2 finds not to follow from its origin while its description does not name the
   * decision (S2-02). The reviser names it when `fixes`; else it changes nothing.
   */
  async function judgedDraft(fixes: boolean) {
    const s = copy();
    const judged = { label: undefined as string | undefined };
    const says = () => Workspace.load(s.root).file("notes.feature")!.data["description"] === SAID;
    script = {
      "g2.trace:notes.feature:": (call) => {
        judged.label ??= call.label;
        return call.label === judged.label && !says() ? { label: call.label, output: { supported: false, quote: "", reason: "The decision does not say it." } } : undefined;
      },
      "ir.revise": (call) => ({ label: call.label, output: { answers: [], operations: fixes ? [{ file: FEATURE, op: "replace", at: "description", yaml: SAID }] : [] } }),
    };
    probeOn(s);
    api.irBump(s.root, "notes.feature", "minor");
    api.irEdit(s.root, "notes.feature", [{ file: FEATURE, op: "replace", at: PATCH.at, yaml: PATCH.yaml }], NOW());
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    const asked = await drive(s, started.id, { until: (x) => x.waiting?.act === "finding.decide" });
    return { s, id: started.id, judged, asked };
  }

  it("a judge's finding that does not block is a question before the green light; kept as it is, the flow goes on to its one green light (S2-02)", async () => {
    const { s, id, judged, asked } = await judgedDraft(false);
    const element = judged.label!.split(":").slice(2).join(":");
    expect(asked.last).toMatchObject({ phase: "g2", step: "answer", next: null, change: { status: "ready", verify: { ok: true } }, waiting: { who: "person", what: "answer", act: "finding.decide", subject: "notes.feature" } });
    // A program checked what the trace rests on: the engine proposes to change the IR; the person keeps it, saying what answers it.
    expect(asked.last.waiting!.questions).toEqual([
      expect.objectContaining({ id: `g2.untraced:${element}`, by: "g2.finding", default: expect.stringMatching(/^change:/), about: ["notes.feature", element], gate: "G2", artifact: "notes.feature", judged: expect.objectContaining({ judge: "verifier", check: "g2.trace", element, evidence: expect.objectContaining({ verified: true }) }) }),
    ]);
    const { phases, acts } = await drive(s, id);
    expect(phases).toEqual(["g2", "green-light", "g4", "done"]);
    // The person's answer is an act, and no decision: the green light is the flow's one approval.
    expect(acts).toEqual(["answer", "evaluator", "green-light"]);
    expectOneApproval(s.root, id);
    expect(findingDecisions(s.root).map((d) => [d["finding"], d["decision"], d["proposed"]])).toEqual([[`g2.untraced:${element}`, "keep", "change"]]);
  });

  it("a person who has a judge's finding changed sends the flow back to the reviser, then Verify, then the one green light (S2-02)", async () => {
    const { s, id, asked } = await judgedDraft(true);
    const q = asked.last.waiting!.questions![0]!;
    api.findingDecide(s.root, "G2", "notes.feature", q.id, "uphold", "Say which decision the file follows from.", OWNER, NOW());
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ phase: "g2", next: "revise", waiting: null });
    expect((await flowNext(s, id)).ran).toBe("revise");
    expect(loadChange(s.root, id).status).toBe("revised");
    expect(Workspace.load(s.root).file("notes.feature")!.data["description"]).toBe(SAID);
    const { acts, last } = await drive(s, id);
    expect(last.phase).toBe("done");
    const steps = last.change.steps!;
    expect(steps.slice(steps.lastIndexOf("revise"), steps.lastIndexOf("revise") + 3)).toEqual(["revise", "verify", "green-light-packet"]);
    expect(acts).toEqual(["evaluator", "green-light"]);
    expectOneApproval(s.root, id);
    expect(findingDecisions(s.root).map((d) => [d["decision"], d["proposed"]])).toEqual([["change", "change"]]);
  });

  it("the green light's packet says what was clarified and where each answer came from, and what no judge read; never with a question open (S2-04)", async () => {
    const { s, id, judged, asked } = await judgedDraft(false);
    const element = judged.label!.split(":").slice(2).join(":");
    // A question is open: the packet is not staged, and says which.
    await expect(api.changeResultPacket(s, id)).rejects.toMatchObject({ rule: "packet/open-question", message: expect.stringContaining(`g2.untraced:${element}`) });
    api.findingDecide(s.root, "G2", "notes.feature", asked.last.waiting!.questions![0]!.id, "dismiss", "answered by TR-2: the file says where the notes come from", OWNER, NOW());
    const packet = await api.changeResultPacket(s, id);
    expect(packet.result.clarified).toEqual([{ by: "verifier", question: expect.stringContaining("decision D-001"), answer: expect.stringMatching(/^The IR stays as it is: answered by TR-2/), provenance: { kind: "rule", ref: "TR-2" }, ref: `g2.untraced:${element}` }]);
    // The feature has parts with no origin; the app's composition, frozen again as a dependent, is read by no judge.
    expect(packet.result.unread.map((u) => [u.ir, u.composition])).toEqual([["notes.feature", false], ["notes.app", true]]);
    expect(packet.result.unread[0]!.noOrigin.length).toBeGreaterThan(0);
    // In this order, in words: identifiers are in the references only.
    const headings = packet.text.split("\n").filter((l) => l.startsWith("## "));
    expect(headings).toEqual(["## What the change does", "## What was clarified", "## What the green light does", "## The policy", "## What no judge read", "## References"]);
    expect(packet.text).toContain("A reviewer of the specification asked about one of its parts: it stays as it is (from a rule of the team).");
    expect(packet.problems).toEqual([]);
    // What was clarified is part of what the person approves: another answer is another packet.
    expect(resultHash({ ...packet.result, clarified: [{ ...packet.result.clarified[0]!, provenance: { kind: "person" } }] })).not.toBe(packet.hash);
  });

  /** A draft of notes.feature that Verify passes, driven to `until`; the reviser changes nothing. */
  async function plainDraft(until: (x: Awaited<ReturnType<typeof flowStatus>>) => boolean, prepare?: (s: S & { tools: FakeTools }) => Promise<void>) {
    const s = copy();
    await prepare?.(s);
    script = { "ir.revise": (call) => ({ label: call.label, output: { answers: [], operations: [] } }) };
    probeOn(s);
    api.irBump(s.root, "notes.feature", "minor");
    api.irEdit(s.root, "notes.feature", [{ file: FEATURE, op: "replace", at: PATCH.at, yaml: PATCH.yaml }], NOW());
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    const { last } = await drive(s, started.id, { until });
    return { s, id: started.id, last };
  }
  // The app's unsigned release build (G4): a program no repair loop answers.
  const BROKEN = { code: 65, output: "error: the release build failed: the archive step could not sign nothing" };

  it("a program that fails after the green light changes nothing, and returns the flow to iteration with a question; answered hand, the flow goes on (S2-05)", async () => {
    const { s, id, last } = await plainDraft((x) => x.waiting?.what === "green-light");
    const before = readFileSync(join(s.root, FEATURE), "utf8");
    const builds = s.tools.release;
    s.tools.release = BROKEN;
    await expect(flowGreenLight(s, id, last.waiting!.packet!, { key: OWNER })).rejects.toBeInstanceOf(ChangeStopped);
    // Nothing in the project changed: the draft is a draft, and no green light is recorded.
    expect(readFileSync(join(s.root, FEATURE), "utf8")).toBe(before);
    expect(loadApprovals(s.root).filter((a) => a.artifact === id)).toEqual([]);
    const asked = flowStatus(s.root, id, NOW());
    expect(asked).toMatchObject({ phase: "green-light", next: null, waiting: { what: "answer", act: "flow.answer", questions: [{ id: "F-1", by: "failure", question: expect.stringMatching(/^After the green light, a program failed and nothing changed in the project: .*the unsigned release build fails.* What should change\?$/) }] } });
    expect(() => flowAnswer(s.root, id, "the build", "F-1", NOW())).toThrow(/"spec", "hand" or "pack"/);
    flowAnswer(s.root, id, "hand: the module people own is fixed", "F-1", NOW());
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ next: "green-light-packet", waiting: { what: "unblock", act: "flow.next", why: expect.stringContaining("code people own") } });
    // The person fixed what failed; flow.next stages the packet again, and the one green light applies.
    s.tools.release = builds;
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    const { last: done } = await drive(s, id);
    expect(done.phase).toBe("done");
    expectOneApproval(s.root, id);
    expect(loadVerdicts(s.root).filter((v) => v.change === id).length).toBeGreaterThan(0);
  });

  it("a program that fails while the green light's packet is staged asks too; answered spec, the reviser reads what failed, then Verify, then the green light (S2-05)", async () => {
    const { s, id } = await plainDraft((x) => x.next === "green-light-packet");
    const builds = s.tools.release;
    s.tools.release = BROKEN;
    await expect(flowNext(s, id)).rejects.toBeInstanceOf(ChangeStopped);
    expect(flowStatus(s.root, id, NOW()).waiting).toMatchObject({ what: "answer", questions: [{ id: "F-1", by: "failure", question: expect.stringMatching(/^While the green light's packet was staged/) }] });
    flowAnswer(s.root, id, "spec: the title's failure must be declared where the editor reads it", "F-1", NOW());
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ phase: "g2", next: "revise", waiting: null });
    s.tools.release = builds;
    expect((await flowNext(s, id)).ran).toBe("revise");
    const revise = s.provider.calls.filter((c) => c.label.startsWith("ir.revise:")).at(-1)!;
    expect(JSON.stringify(revise.messages) + JSON.stringify(revise.system)).toContain("the title's failure must be declared");
    expect((await flowNext(s, id)).ran).toBe("verify");
    const { last, acts } = await drive(s, id);
    expect(last.phase).toBe("done");
    expect(acts).toEqual(["evaluator", "green-light"]);
    expectOneApproval(s.root, id);
  });

  it("code people own that the new code would rewrite is a question, not hand.decide: keep, accept or adapt; accepted, the next staging takes the model's code (S2-05, T2)", async () => {
    const UNIT = "Sources/NotesFeature/CreateNote.swift";
    const BY_HAND = "// tuned by hand";
    const { s, id } = await plainDraft(
      (x) => x.next === "green-light-packet",
      async (s) => {
        const full = join(s.root, GEN, UNIT);
        const lines = readFileSync(full, "utf8").split("\n");
        lines.splice(1, 0, BY_HAND);
        writeFileSync(full, lines.join("\n"));
        await api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "pack-gap", key: OWNER });
        // A new implementer guide: the person's code is checked again under a new key, and its tests fail with their bytes.
        const guide = join(s.root, ".sherpa/packs/ios/skills/implementer.md");
        writeFileSync(guide, `${readFileSync(guide, "utf8")}\n- Prefer early returns.\n`);
        const exec = s.exec;
        const rootOf = (cwd: string): string => (existsSync(join(cwd, ".sherpa")) ? cwd : rootOf(dirname(cwd)));
        s.exec = async (program, args, options) => {
          const result = await exec(program, args, options);
          const root = options?.cwd ? rootOf(options.cwd) : s.root;
          if (s.tools.ran.at(-1) === "test" && args.some((a) => a.includes("NotesFeatureTests")) && readFileSync(join(root, GEN, UNIT), "utf8").includes(BY_HAND)) return { code: 1, output: "Test Case '-[NotesFeatureTests.NotesFeatureTests test_createNote]' failed: the title is not trimmed", timedOut: false };
          return result;
        };
      },
    );
    await expect(flowNext(s, id)).rejects.toBeInstanceOf(ChangeStopped);
    expect(readFileSync(join(s.root, GEN, UNIT), "utf8")).toContain(BY_HAND);
    const asked = flowStatus(s.root, id, NOW());
    expect(asked.waiting).toMatchObject({ what: "answer", act: "flow.answer", questions: [{ id: "F-1", by: "failure", question: expect.stringContaining(`the code people own at ${UNIT} (ios) no longer fits`), default: expect.stringMatching(/^adapt:/) }] });
    expect(asked.waiting!.questions![0]!.options.map((o: string) => o.split(":")[0])).toEqual(["keep", "accept", "adapt"]);
    expect(() => flowAnswer(s.root, id, "hand: fixed", "F-1", NOW())).toThrow(/"keep", "accept" or "adapt"/);
    flowAnswer(s.root, id, "accept: the regenerated code does what mine did", "F-1", NOW());
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ next: "green-light-packet", waiting: { what: "unblock", act: "flow.next" } });
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    const { last } = await drive(s, id);
    expect(last.phase).toBe("done");
    expectOneApproval(s.root, id);
    // The model's code replaced the person's, which is retired, not escalated: no hand.decide was ever asked.
    expect(readFileSync(join(s.root, GEN, UNIT), "utf8")).not.toContain(BY_HAND);
    const hand = parse(readFileSync(join(s.root, ".sherpa/units/ios.yaml"), "utf8"));
    expect(hand.files?.[UNIT]).toBeUndefined();
    expect(hand.retired.at(-1)).toMatchObject({ path: UNIT, status: "retired" });
  });

  it("the green light is not proposed while the evaluator could not confirm something; each is a question, and the packet says what the person answered (S2-06)", async () => {
    const { s, id } = await plainDraft((x) => x.next === "green-light-packet");
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    const asked = flowStatus(s.root, id, NOW());
    // The sample's judges are not measured over their floor since the verifier's prompt changed (G0 accepts it again at S3-01).
    expect(asked).toMatchObject({ phase: "green-light", next: null, waiting: { what: "answer", act: "flow.answer", why: expect.stringMatching(/^the green light is not proposed yet: the evaluator could not confirm/) } });
    const questions = asked.waiting!.questions!;
    expect(questions.length).toBeGreaterThan(0);
    expect(questions.every((q) => q.by === "evaluator" && /^The evaluator could not confirm that .* Is it intended\?$/.test(q.question) && q.default.startsWith("yes:"))).toBe(true);
    // No packet waits: there is nothing to give a green light on.
    await expect(flowGreenLight(s, id, "sha256:0", { key: OWNER })).rejects.toThrow(/does not wait for its green light/);
    expect(() => flowAnswer(s.root, id, "maybe", questions[0]!.id, NOW())).toThrow(/"yes".*or "no"/);
    for (const q of questions) flowAnswer(s.root, id, `yes: the test means it (${q.id})`, q.id, NOW());
    // Staged again, it proposes the green light, and its packet lists what the person answered.
    expect(flowStatus(s.root, id, NOW()).next).toBe("green-light-packet");
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    const lit = flowStatus(s.root, id, NOW());
    expect(lit.waiting).toMatchObject({ what: "green-light" });
    const packet = await api.changeResultPacket(s, id);
    expect(packet.result.clarified.filter((c) => c.question.startsWith("The evaluator could not confirm")).map((c) => c.answer)).toEqual(questions.map((q) => `yes: the test means it (${q.id})`));
    const { last, acts } = await drive(s, id);
    expect(last.phase).toBe("done");
    expect(acts).toEqual(["green-light"]);
    expectOneApproval(s.root, id);
  });

  it("answered no, what the evaluator could not confirm sends the draft to the reviser, then Verify (S2-06)", async () => {
    const { s, id } = await plainDraft((x) => x.next === "green-light-packet");
    await flowNext(s, id);
    const [first, ...rest] = flowStatus(s.root, id, NOW()).waiting!.questions!;
    flowAnswer(s.root, id, "no: a scenario must notice an empty title", first!.id, NOW());
    for (const q of rest) flowAnswer(s.root, id, "yes", q.id, NOW());
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ phase: "g2", next: "revise" });
    expect((await flowNext(s, id)).ran).toBe("revise");
    const revise = s.provider.calls.filter((c) => c.label.startsWith("ir.revise:")).at(-1)!;
    expect(JSON.stringify(revise.messages) + JSON.stringify(revise.system)).toContain("a scenario must notice an empty title");
  });

  it("a change a person asked for that the reviser does not make blocks Verify; past the reviser's attempts the flow waits for a person (S2-02)", async () => {
    const { s, id, asked } = await judgedDraft(false);
    api.findingDecide(s.root, "G2", "notes.feature", asked.last.waiting!.questions![0]!.id, "uphold", "Say which decision the file follows from.", OWNER, NOW());
    const { last } = await drive(s, id);
    expect(last.change.verify).toMatchObject({ ok: false, blocking: [expect.objectContaining({ check: "g2/asked-change" })] });
    expect(last.waiting).toMatchObject({ what: "unblock", why: expect.stringMatching(/a person asked for a change .* attempts/) });
  });

  it("flow B: a token's value, and a backport through its checks, by the same loop", async () => {
    const s = copy();
    script = {};
    const token = flowStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect(flowStatus(s.root, token.id, NOW())).toMatchObject({ flow: "B", phase: "green-light", next: "green-light-packet" });
    expect((await drive(s, token.id)).phases).toEqual(["green-light", "g4", "done"]);

    const t = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(t);
    const backport = flowStart(t.root, { mode: "code", target: "ios", diff: editByHand(t.root) }, NOW());
    expect(flowStatus(t.root, backport.id, NOW())).toMatchObject({ phase: "diff", next: "read" });
    const driven = await drive(t, backport.id, { answers: ["Yes, keep it", "Yes, keep it", "Yes, keep it"], intent: INTENT });
    expect(driven.phases).toEqual(["diff", "backport", "green-light", "g4", "done"]);
    expect(driven.acts.filter((a) => a.startsWith("confirm") || a === "green-light")).toEqual(["confirm scenarios", "green-light"]);
  });

  it("flow A for a new feature: an incremental interview, the brief merged, G1 again, new files beside the frozen ones, to the Result (0172)", async () => {
    const s = copy();
    const TAGS = [
      'sherpa: "0.1"', "kind: domain", "id: notes.tags", "version: 0.1.0", "status: draft", "title: Note tags", "description: A word a user puts on a note to find it again.",
      "origin: {type: decision, ref: D-001}", "log: notes", "risk: {level: low}", "", "provides:", "  - {element: TagKind, kind: type}", "requires: []", "", "types:",
      "  - id: TagKind", "    kind: enum", "    title: Tag kind", "    description: What a tag says about a note.", "    origin: {type: decision, ref: D-001}", "    values:",
      "      - {id: personal, title: Personal, description: A tag for the user's own notes.}", "      - {id: work, title: Work, description: A tag for notes about work.}", "",
    ].join("\n");
    const developerTurns = (call: ProviderCall) => [...(call.messages.map((m) => (typeof m.content === "string" ? m.content : "")).join("\n")).matchAll(/^\[(\d+)\] developer:/gm)].map((m) => Number(m[1]));
    const seen: ProviderCall[] = [];
    script = {
      "interview.delta.turn:": (call) => {
        seen.push(call);
        const asked = (JSON.stringify(call.messages).match(/\] interviewer:/g) ?? []).length;
        return { label: call.label, output: asked === 0 ? { done: false, question: "Is a tag one of a few kinds, personal or work?", options: ["Personal or work", "Any word"], default: "Personal or work" } : { done: true, question: "" } };
      },
      "interview.delta.brief:": (call) => {
        const brief = parse(readFileSync(join(s.root, ".sherpa/briefs/notes.brief.yaml"), "utf8"));
        const next = Math.max(...brief.expectedResult.map((x: any) => Number(x.id.slice(2)))) + 1;
        const turns = developerTurns(call);
        return { label: call.label, output: { terms: [{ term: "tag", definition: "A word a user puts on a note: personal or work.", turns }], expectedResult: [{ id: `R-${next}`, statement: "The user tags a note as personal or work.", turns }], guardrails: [], outOfScope: [], nonFunctional: [], openQuestions: [] } };
      },
      "ir.write.delta:": (call) => ({ label: call.label, output: { files: [{ name: "notes.tags.domain.yaml", yaml: TAGS }], edits: [{ ir: "notes.feature", operations: [{ op: "replace", at: "description", yaml: "'Notes: list, add, change, archive; a note may carry a tag.'" }] }] } }),
    };
    probeOn(s);
    const before = parse(readFileSync(join(s.root, ".sherpa/briefs/notes.brief.yaml"), "utf8"));
    expect(() => flowStart(s.root, { mode: "spec", brief: "nobody", request: "x" }, NOW())).toThrow(/no brief nobody/);
    const started = flowStart(s.root, { mode: "spec", brief: "notes", request: "People want to tag their notes." }, NOW());
    expect(started).toMatchObject({ mode: "spec", entry: "interview-delta", brief: "notes", transcript: "notes.2" });
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ flow: "A", phase: "interview", next: "interview" });
    // To the Result packet: the stand-in tools build and test the sample's modules only, not a new one (the Result of several
    // files, to G4, is the creation's test in flows.test.ts).
    const { phases, acts, last } = await drive(s, started.id, { answers: ["1"], until: (x) => x.next === "green-light-packet" });
    expect(phases).toEqual(["interview", "g1", "ir", "g2", "green-light"]);
    // The interview's answer, the brief confirmed, then the brief's open question closed before the green light (S2-04).
    expect(acts).toEqual(["answer", "confirm brief", "answer"]);
    expect(last).toMatchObject({ phase: "green-light", next: "green-light-packet", waiting: null, change: { status: "ready", verify: { ok: true } } });
    // Before its green light the flow has no decision: the brief confirmed is an answer (0183).
    expect(last.count).toMatchObject({ decisions: 0 });
    // The interviewer had the brief as data; the brief kept every old statement as it was, and names the new transcript.
    expect(JSON.stringify(seen[0]!.messages)).toContain("notes.brief.yaml");
    const after = parse(readFileSync(join(s.root, ".sherpa/briefs/notes.brief.yaml"), "utf8"));
    expect(stringify(after.expectedResult.slice(0, before.expectedResult.length))).toBe(stringify(before.expectedResult));
    expect(after.expectedResult.at(-1)).toMatchObject({ interview: "notes.2" });
    expect(after.interviews).toEqual([{ path: ".sherpa/briefs/notes.2.interview.yaml", hash: expect.stringMatching(/^sha256:/) }]);
    // The new file beside the frozen ones, and the next version of the feature the writer edited, both drafts for the Result.
    const change = loadChange(s.root, started.id);
    expect(change).toMatchObject({ irs: ["notes.tags", "notes.feature"], ir: "notes.feature", from: "0.1.0" });
    const ws = Workspace.load(s.root);
    expect(ws.file("notes.tags")).toMatchObject({ version: "0.1.0", data: { status: "draft" } });
    expect(ws.file("notes.feature")).toMatchObject({ version: "0.2.0", data: { status: "draft" } });
    expect(ws.frozen.get("notes.feature")!.map((c) => c.version)).toEqual(["0.1.0"]);
    expect(api.irReplay(s.root, "notes.tags").ok && api.irReplay(s.root, "notes.feature").ok).toBe(true);
  });

  it("a flow behind its base waits for a rebase, and its decisions are void", async () => {
    const s = copy();
    script = {};
    const started = flowStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    await flowNext(s, started.id);
    expect(flowStatus(s.root, started.id, NOW()).waiting).toMatchObject({ what: "green-light" });
    // Someone else freezes a new version meanwhile: the base moved.
    api.irBump(s.root, "notes.domain", "patch");
    await freeze(s, "notes.domain");
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ step: "rebase", next: null, waiting: { what: "rebase", act: "flow.rebase" } });
    expect((await flowNext(s, started.id)).ran).toBeNull();
    api.changeRebase(s.root, started.id, NOW());
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ next: "green-light-packet" });
  });
});

describe("over the server (M15, 0121)", () => {
  const ask = (rpc: RpcServer, id: number, method: string, params: Record<string, unknown>) => rpc.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params })) as Promise<any>;

  it("a Change's step tells its parts as progress, and rpc.cancel stops it between them: one mechanism for both", async () => {
    const s = copy();
    script = {};
    const rpc = new RpcServer(s.root, { provider: s.provider, exec: s.exec, now: NOW });
    const events: any[] = [];
    let cancelled: Promise<any> | undefined;
    rpc.attach({
      send: (m: any) => {
        const e = m.params;
        events.push(e);
        if (!cancelled && e?.type === "progress" && e.change && e.step === "generate") cancelled = ask(rpc, 9, "rpc.cancel", { call: e.call });
      },
    });
    const started = await ask(rpc, 1, "flow.start", { target: "ios", diff: editToken(s.root) });
    const id = started.result.id as string;
    expect(started.result.status).toBe("token");
    const packet = await ask(rpc, 2, "flow.greenLightPacket", { id });
    expect(packet.error).toMatchObject({ code: -32800, data: { exit: 4, cancelled: true, started: true } });
    expect((await cancelled)!.result).toMatchObject({ state: "running" });
    const progress = events.filter((e) => e.type === "progress" && e.change === id);
    expect(progress[0]).toMatchObject({ method: "flow.greenLightPacket", change: id, done: 0, of: expect.any(Number), what: expect.any(String), at: expect.any(String) });
    // A part is told once: as progress, never also as a log entry.
    expect(events.filter((e) => e.type === "log" && e.entry?.event === "progress")).toEqual([]);
    expect(events.filter((e) => e.type === "stage").at(-1)).toMatchObject({ method: "flow.greenLightPacket", phase: "cancelled", exit: 4 });
    expect(loadChange(s.root, id).status).toBe("token");
    const status = await ask(rpc, 3, "flow.status", { id });
    expect(status.result.change.status).toBe("token");
    expect((await ask(rpc, 4, "flow.cost", { id })).result).toMatchObject({ change: id, costUsd: expect.any(Number) });
    // A Spec Change names its feature; a Code Change its diff.
    expect(await ask(rpc, 5, "flow.start", { mode: "spec" })).toMatchObject({ error: { code: -32602, data: { exit: 2 } } });
    expect(await ask(rpc, 6, "flow.start", { target: "ios" })).toMatchObject({ error: { code: -32602, data: { exit: 2 } } });
  });
});

/**
 * The three behaviours `docs/sherpa.md` (Appendix A) suspected from reading the code, each reproduced with the stand-in and
 * the fake tools: no model and no platform tool is called.
 */
describe("three behaviours suspected by reading the code (sherpa.md, Appendix A)", () => {
  const INTENT = "Once the user changes the title after a failed save, the notice of the failure goes away.";

  // Reproduced, not fixed: an owner's decision. A flow A from a typed intent whose scenario writer keeps no scenario goes to
  // `behavior` with no draft (proposeForChange's path for flow B's neutral edit). flow.status then says `revise`, the reviser
  // refuses the frozen IR, and from then on every flow.next fails at Verify ("has no draft to verify") with `waiting: null`:
  // no draft is opened and no question reaches a person. The fix is a choice the code does not make for itself (ask the person
  // for the intent again in a new round, re-propose up to the limit, or open an exception packet), and setIntent refuses a
  // flow at `behavior`, so it is not a local change. Left to the owner; un-skip once the choice is made.
  it("flow A from an intent whose scenario writer keeps no scenario waits for a person instead of failing at every step (S1-11)", async () => {
    const s = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [] } }) };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    expect((await flowNext(s, started.id)).ran).toBe("scenarios");
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("frozen");
    expect(flowStatus(s.root, started.id, NOW()).waiting).toMatchObject({ who: "person", act: expect.any(String) });
  });

  it("a stalled intent past the rounds the loop takes opens an exception packet (S1-11)", async () => {
    const s = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [] } }) };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    for (const n of [2, 3]) {
      expect((await flowNext(s, started.id)).ran).toBe("scenarios");
      expect(flowStatus(s.root, started.id, NOW()).waiting).toMatchObject({ what: "intent", questions: [{ by: "stall" }] });
      api.changeIntent(s.root, started.id, `${INTENT} Said again, round ${n}.`, { key: OWNER }, NOW());
    }
    expect((await flowNext(s, started.id)).ran).toBe("scenarios");
    expect(() => api.changeIntent(s.root, started.id, `${INTENT} Said a fourth time.`, { key: OWNER }, NOW())).toThrow(/rounds/);
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ step: "decide", waiting: { what: "decide", act: "flow.decide" } });
  });

  // Restated for S1-02 (0180): a Result is applied in a copy, so one stopped after its freezes leaves the project as it was.
  it("a Result stopped after its freezes changes nothing in the project, does not make the flow behind, and can be asked for again", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    const asked = (await drive(s, started.id, { until: (st) => st.waiting?.what === "green-light" })).last;
    const before = files(s.root, [".sherpa/ir", ".sherpa/approvals", "generated"]);
    // The signed Result is cancelled once it froze both drafts (in its copy), before it writes the code again.
    const controller = new AbortController();
    let g2 = 0;
    const session = { ...s, signal: controller.signal, onProgress: (p: any) => { if (p.step === "g2") g2 += 1; if (p.step === "generate" && g2 > 2) controller.abort(); } };
    await expect(flowGreenLight(session, started.id, asked.waiting!.packet!, { key: OWNER })).rejects.toThrow(ChangeCancelled);
    const ws = Workspace.load(s.root);
    expect(["notes.feature", "notes.app"].map((x) => [ws.file(x)!.data["status"], ws.file(x)!.version])).toEqual([["draft", "0.2.0"], ["frozen", "0.1.0"]]); // the dependent bump of notes.app happens only in the Result
    expect(files(s.root, [".sherpa/ir", ".sherpa/approvals", "generated"]), "the stopped Result changed the project").toEqual(before);
    const status = flowStatus(s.root, started.id, NOW());
    expect(status.behind).toBeUndefined();
    expect(status.change.status).not.toBe("behind");
    expect(status.change.made ?? []).toEqual([]);
    expect(status.change.result?.applied).not.toBe(true);
    expect(status.change.outcome).toMatch(/not applied, and nothing in the project changed/);
    const { last } = await drive(s, started.id);
    expect(last.change.status).toBe("done");
  });

  it("a neutral flow B goes from its intent to the checks on the code: no revise of a frozen IR, no revision spent", async () => {
    const s = copy();
    script = {};
    const change = flowStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("frozen");
    // The advanced step refuses the frozen IR before it counts a revision.
    await expect(api.changeRevise(s, change.id)).rejects.toThrow(/frozen/);
    expect(loadChange(s.root, change.id)).toMatchObject({ status: "behavior", rounds: [{ revisions: 0 }] });
    expect(flowStatus(s.root, change.id, NOW())).toMatchObject({ phase: "backport", next: "check", waiting: null });
    expect((await flowNext(s, change.id)).ran).toBe("check");
    expect(loadChange(s.root, change.id).status).toBe("neutral");
  });
});

describe("before an edit is kept on one platform, sherpa proposes how every platform would do it (S2-07)", () => {
  const HAPTIC = "a light tactile feedback when a note is saved";
  /** A neutral code flow on iOS, at its cross-platform step, with what the model says about the edit. */
  async function crossing(said: { adds: boolean; behaviour: string; proposal: { words: string; mapping: { target: string; how: string }[] }; gap: { what: string; extension: string } }) {
    const s = copy();
    script = { "cross.platform:": (call) => ({ label: call.label, output: said }) };
    const change = flowStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// haptic on save") }, NOW());
    api.changeIntent(s.root, change.id, "A small feeling of confirmation on save.", { neutral: true, key: OWNER }, NOW());
    expect((await flowNext(s, change.id)).ran).toBe("check");
    expect(loadChange(s.root, change.id).status).toBe("neutral");
    expect(flowStatus(s.root, change.id, NOW())).toMatchObject({ phase: "backport", next: "cross-platform" });
    expect((await flowNext(s, change.id)).ran).toBe("cross-platform");
    return { s, id: change.id };
  }
  const PROPOSED = {
    adds: true,
    behaviour: HAPTIC,
    proposal: { words: "When a note is saved, the user feels a light confirmation.", mapping: [{ target: "ios", how: "UIImpactFeedbackGenerator, light" }, { target: "android", how: "HapticFeedbackConstants.CONFIRM" }] },
    gap: { what: "", extension: "" },
  };

  it("an edit that adds something a user notices gets the proposal as a question; refused, it is kept on this platform only", async () => {
    const { s, id } = await crossing(PROPOSED);
    const asked = flowStatus(s.root, id, NOW());
    expect(asked).toMatchObject({ phase: "backport", waiting: { what: "answer", act: "flow.answer", questions: [{ id: "XP-1", by: "crossplatform", default: expect.stringMatching(/^accept:/) }] } });
    const q = asked.waiting!.questions![0]!;
    expect(q.question).toContain(HAPTIC);
    expect(q.question).toContain("On ios: UIImpactFeedbackGenerator, light.");
    expect(q.question).toContain("On android: HapticFeedbackConstants.CONFIRM.");
    expect(() => flowAnswer(s.root, id, "maybe", "XP-1", NOW())).toThrow(/"accept" or "refuse"/);
    flowAnswer(s.root, id, "refuse: only iOS users expect it", "XP-1", NOW());
    expect(Workspace.load(s.root).file("notes.feature")!.data["status"]).toBe("frozen");
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    expect(loadChange(s.root, id).asked).toMatchObject({ what: "green-light", fate: "platform-only", reason: "platform-quirk" });
  });

  it("accepted, the flow goes on as a backport of the proposal: a draft, and the reviser reads what to say", async () => {
    const { s, id } = await crossing(PROPOSED);
    flowAnswer(s.root, id, "accept: every platform should do it", "XP-1", NOW());
    const ws = Workspace.load(s.root);
    expect(ws.file("notes.feature")!.data["status"]).toBe("draft");
    expect(loadChange(s.root, id)).toMatchObject({ status: "revised", route: "backport" });
    expect(flowStatus(s.root, id, NOW()).next).toBe("revise");
    script["ir.revise"] = (call) => ({ label: call.label, output: { answers: [], operations: [] } });
    expect((await flowNext(s, id)).ran).toBe("revise");
    const revise = s.provider.calls.filter((c) => c.label.startsWith("ir.revise:")).at(-1)!;
    expect(JSON.stringify(revise.messages) + JSON.stringify(revise.system)).toContain("When a note is saved, the user feels a light confirmation.");
  });

  it("when the vocabulary cannot say it, the extension is recorded as a follow-up, not applied, and the edit stays on this platform", async () => {
    const { s, id } = await crossing({ adds: true, behaviour: HAPTIC, proposal: { words: "", mapping: [] }, gap: { what: "a kind of feedback the user feels", extension: "a feedback element in the feature schema, mapped by each pack" } });
    const before = readFileSync(join(s.root, FEATURE), "utf8");
    const q = flowStatus(s.root, id, NOW()).waiting!.questions![0]!;
    expect(q.question).toContain("the specification has no way to say it: a kind of feedback the user feels");
    expect(q.options.map((o) => o.split(":")[0])).toEqual(["keep", "set aside"]);
    flowAnswer(s.root, id, "keep: until the pack can say it", q.id, NOW());
    expect(parse(readFileSync(join(s.root, ".sherpa/followups", `${id}.yaml`), "utf8"))).toMatchObject({ change: id, missing: "a kind of feedback the user feels", extension: "a feedback element in the feature schema, mapped by each pack" });
    expect(readFileSync(join(s.root, FEATURE), "utf8")).toBe(before);
    expect(existsSync(join(s.root, "packs"))).toBe(existsSync(join(base.root, "packs")));
    expect((await flowNext(s, id)).ran).toBe("green-light-packet");
    expect(loadChange(s.root, id).asked).toMatchObject({ fate: "platform-only", reason: "platform-quirk" });
  });
});

describe("a person who changes the fate before signing gets a new packet (S1-07)", () => {
  it("flow.next with another fate stages the Result again, and the new packet is the one signed", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("neutral");
    // A tidier editor adds nothing a user notices: the cross-platform step asks nothing (S2-07).
    expect((await flowNext(s, change.id)).ran).toBe("cross-platform");
    expect((await flowNext(s, change.id)).ran).toBe("green-light-packet");
    const first = flowStatus(s.root, change.id, NOW()).waiting!;
    expect(first).toMatchObject({ what: "green-light" });
    // The same fate again runs nothing; another fate stages another packet.
    expect((await flowNext(s, change.id, { fate: (loadChange(s.root, change.id).asked?.fate ?? "discarded") as "absorbed" | "discarded" | "platform-only" })).ran).toBeNull();
    const next = await flowNext(s, change.id, { fate: "platform-only", reason: "neutral" });
    expect(next.ran).toBe("green-light-packet");
    const second = flowStatus(s.root, change.id, NOW()).waiting!.packet!;
    expect(second).not.toBe(first.packet);
    expect(loadChange(s.root, change.id).asked).toMatchObject({ fate: "platform-only", packet: second });
    await expect(flowGreenLight(s, change.id, first.packet!, { key: OWNER })).rejects.toThrow(/not what waits/);
    await flowGreenLight(s, change.id, second, { key: OWNER });
    expect(loadChange(s.root, change.id)).toMatchObject({ route: "platform-only", result: { fate: "platform-only", applied: true } });
  });
});

describe("a frozen version without its approval's record (S1-08)", () => {
  it("status lists it, and repairs nothing", async () => {
    const s = copy();
    const file = Workspace.load(s.root).file("notes.feature")!;
    const approval = (file.data["frozen"] as { approval: string }).approval;
    rmSync(join(s.root, ".sherpa/approvals", `${approval}.yaml`));
    expect(api.status(s.root)["unapproved"]).toEqual([{ ir: "notes.feature", version: file.version, approval }]);
    expect(existsSync(join(s.root, ".sherpa/approvals", `${approval}.yaml`))).toBe(false);
  });
});

/** The text of every file under the given folders, by path. */
const files = (root: string, folders: string[]): Record<string, string> => {
  const out: Record<string, string> = {};
  const walk = (rel: string) => {
    const full = join(root, rel);
    if (!existsSync(full)) return;
    for (const entry of readdirSync(full, { withFileTypes: true })) {
      const path = join(rel, entry.name);
      if (entry.isDirectory()) walk(path);
      else out[path] = readFileSync(join(root, path), "utf8");
    }
  };
  for (const f of folders) walk(f);
  return out;
};

describe("reads write nothing (S1-03, C-4)", () => {
  const ask = (rpc: RpcServer, id: number, method: string, params: Record<string, unknown>) => rpc.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params })) as Promise<any>;
  /** A frozen version of notes.domain the flow did not make: the base moved under it. */
  const moveBase = (root: string) => {
    const frozenDir = join(root, ".sherpa/ir/frozen/notes.domain");
    const other = parse(readFileSync(join(frozenDir, "0.1.0.yaml"), "utf8")) as Record<string, unknown> & { frozen: { hash: string } };
    other["version"] = "0.1.1";
    other.frozen.hash = irHash(other);
    writeFileSync(join(frozenDir, "0.1.1.yaml"), stringify(other));
  };

  it("flow.status on a flow whose base moved says behind, and leaves the record and the approvals as they were; the next write records it", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    const packet = await api.changeResultPacket(s, change.id);
    const done = await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    moveBase(s.root);
    const before = files(s.root, [".sherpa"]);
    const status = flowStatus(s.root, change.id, NOW());
    expect(status).toMatchObject({ step: "rebase", next: null, waiting: { what: "rebase", act: "flow.rebase" } });
    expect(status.behind).toMatch(/notes.domain@0.1.1/);
    expect(status.change.status).toBe("result");
    expect(api.changeStatus(s.root, change.id, NOW()).change.status).toBe("result");
    expect(files(s.root, [".sherpa"])).toEqual(before);
    // The next write records the move, and voids the Result's approvals.
    await expect(api.changeReady(s, change.id)).rejects.toThrow(ChangeBehind);
    expect(loadChange(s.root, change.id)).toMatchObject({ status: "behind", before: "result" });
    for (const a of done.result!.approvals) expect(existsSync(join(s.root, ".sherpa/approvals", `${a}.yaml`))).toBe(false);
  });

  it("a finished flow does not fall behind when it is read (N-15)", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    const packet = await api.changeResultPacket(s, change.id);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    await api.changeReady(s, change.id);
    moveBase(s.root);
    const before = files(s.root, [".sherpa"]);
    expect(flowStatus(s.root, change.id, NOW())).toMatchObject({ step: "done", waiting: null });
    expect(flowStatus(s.root, change.id, NOW()).behind).toBeUndefined();
    expect(files(s.root, [".sherpa"])).toEqual(before);
  });

  it("no method the server answers as a read changes a file of the project", async () => {
    const s = copy();
    script = {};
    // A flow waiting for its Result, and a base that moved under it: what a read used to record.
    const started = flowStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    await flowNext(s, started.id);
    const staged = flowStatus(s.root, started.id, NOW()).waiting?.packet;
    expect(staged).toMatch(/^sha256:/);
    moveBase(s.root);
    const rpc = new RpcServer(s.root, { provider: s.provider, exec: s.exec, now: NOW });
    const params: Record<string, Record<string, unknown>> = {
      "file.read": { path: FEATURE },
      "policy.show": { ir: "notes.feature" },
      "policy.showG3": { ir: "notes.feature", target: "ios" },
      "expect.check": { ir: "notes.feature", scenarios: [] },
      "ir.graph": { id: "notes.feature" },
      "ir.vectors": { id: "notes.feature" },
      "ir.views": { id: "notes.feature" },
      "ir.read": { id: "notes.feature" },
      "ir.refs": { id: "notes.feature", element: "NoteList" },
      "ir.replay": { id: "notes.feature" },
      "generate.plan": { target: "ios" },
      "target.show": { target: "ios" },
      "release.propose": { app: "notes.app" },
      "delivery.show": { app: "notes.app" },
      "library.surface": { app: "notes.app", target: "ios" },
      "release.show": { app: "notes.app" },
      "app.facts": { app: "notes.app", target: "ios" },
      "drift.check": { target: "ios" },
      "finding.list": { gate: "G2", artifact: "notes.feature" },
      "flow.preview": { ir: "notes.feature", refactor: { kind: "rename", element: "NotEditable", to: "ReadOnly" } },
      "flow.packetText": { id: started.id, hash: staged },
    };
    const reads = Object.entries(METHODS).filter(([name, m]) => m.reads && !name.startsWith("rpc."));
    expect(reads.length).toBeGreaterThan(30);
    const before = files(s.root, [".sherpa", "generated", "native"]);
    const refused: string[] = [];
    let n = 0;
    const wrote: string[] = [];
    let seen = before;
    for (const [name] of reads) {
      const p = params[name] ?? (/^(flow|change)\./.test(name) ? { id: started.id } : {});
      const answer = await ask(rpc, ++n, name, p);
      if (answer.error?.code === -32602) refused.push(`${name}: ${answer.error.message}`);
      const now = files(s.root, [".sherpa", "generated", "native"]);
      const changed = [...new Set([...Object.keys(seen), ...Object.keys(now)])].filter((f) => seen[f] !== now[f]);
      if (changed.length > 0) wrote.push(`${name}: ${changed.join(", ")}`);
      seen = now;
    }
    expect(refused, "every read was called with the parameters it takes").toEqual([]);
    expect(wrote, "the reads that changed a file").toEqual([]);
  });
});
