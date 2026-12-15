import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../../src/core/api.js";
import { loadChange, nextChangeId, readDiff } from "../../src/core/backport/change.js";
import { unifiedDiff } from "../../src/core/backport/diff.js";
import { flowConfirm, flowGreenLight, flowNext, flowStart, flowStatus } from "../../src/core/flow/flow.js";
import { runScenarios } from "../../src/core/interpreter/run.js";
import { irHash } from "../../src/core/ir/link.js";
import type { Exec } from "../../src/core/generate/adapter.js";
import type { ScriptedAnswer } from "../../src/core/model/scripted.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import { Workspace } from "../../src/core/workspace.js";
import { fakeTools, frozenSample, type FakeTools } from "../support/code-side.js";
import { drive } from "../support/flow.js";
import { OWNER, PEOPLE, approveAs, freezeAs, proposal } from "../support/signers.js";
import { NOW, freeze } from "../support/stand-in.js";

/**
 * The audit of the correctness of the flows (2026-12-14), adopted by S0-02 (decision 0175). Each test states a behaviour the
 * engine SHOULD have; each is a finding of docs/followup/audit/correctness.md, mapped to its work item in docs/followup/plan.md
 * (Appendix C). Titles carry the finding's ID, then the audit's own test ID. Each was `it.fails` from S0-02 until its work
 * item fixed it; since S1 every one is `it` and states the behaviour the engine has. The copy under docs/followup/audit/ stays
 * unchanged as the historical artefact. Harness copied from test/change.test.ts.
 */

const LONG = 900_000;
const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const TOKENS = "Sources/NotesFeature/MotionTokens.swift";
const DOMAIN_MODEL = "Sources/NotesDomain/NoteLifecycle.swift";
const OTHER_MODEL = "Sources/NotesDomain/NoteInvariants.swift";
const FEATURE = ".sherpa/ir/notes.feature.yaml";
const INTENT = "Once the user changes the title after a failed save, the notice of the failure goes away.";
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

function copy(): S & { tools: FakeTools } {
  const root = mkdtempSync(join(tmpdir(), "sherpa-audit-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S & { tools: FakeTools };
}

function editFile(root: string, rel: string, change: (before: string) => string): string {
  const path = join(root, GEN, rel);
  const before = readFileSync(path, "utf8");
  const after = change(before);
  if (after === before) throw new Error(`no edit made to ${rel}`);
  writeFileSync(path, after);
  return unifiedDiff(rel, before, after);
}
const editByHand = (root: string, line = 'failure = ""') => editFile(root, MODEL, (b) => b.replace('let _ = "editTitle"\n', `let _ = "editTitle"\n${line}\n`));
const editToken = (root: string) => editFile(root, TOKENS, (b) => b.replace("duration: 0.3)", "duration: 0.25)"));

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

/** A person who is only the platform expert of iOS: the role `signResult` lets sign the Result of an iOS change (R7). */
function iosExpert(root: string): string {
  const dir = mkdtempSync(join(tmpdir(), "sherpa-audit-key-"));
  const key = join(dir, "ios-expert");
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", "ios-expert", "-f", key]);
  const people = [...PEOPLE, { id: "ios-expert", name: "iOS Expert", key: readFileSync(`${key}.pub`, "utf8").trim(), roles: ["platform-expert:ios" as const] }];
  api.approversSign(root, proposal(people), OWNER);
  return key;
}

const KOTLIN_TOKENS = "generated/android/notes-feature/src/main/kotlin/generated/notes/feature/MotionTokens.kt";

/** The text of every file under the given folders of a project, by path: what a Result that changes nothing leaves as it was. */
function tree(root: string, folders: string[]): Record<string, string> {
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
}

/** The session with its tools failing for the second target (Android) in the project itself, once `armed` says so: staging copies are not touched. */
function failingSecondTarget(s: S & { tools: FakeTools }): { session: S & { tools: FakeTools }; arm: () => void } {
  let armed = false;
  const exec: Exec = async (program, args, options) =>
    // Since S1-02 the Result applies in a copy of the project: the second target fails wherever it is built once armed.
    armed && options.cwd.includes(join("generated", "android")) ? { code: 1, output: "the second target fails (injected by the test)", timedOut: false } : s.exec!(program, args, options);
  return { session: { ...s, exec } as S & { tools: FakeTools }, arm: () => (armed = true) };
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
}, LONG);

describe("C-1: no roles (P-C), and nothing half-applies (P-A, P-B)", () => {
  // Rewritten for P-C (Appendix C step 3): the audit's premise, a role the signer lacks, no longer exists.
  // Fixed by S1-01 (no roles, 0178) and S1-02 (the Result applies in a copy, then one journaled swap).
  it("C-1 (audit test C-1a): a token flow by any person applies fully on both targets; with the second target failing, it changes nothing", async () => {
    // Any person: here one who today holds only the iOS platform-expert role.
    const s = copy();
    script = {};
    const expert = iosExpert(s.root);
    const kotlin = join(s.root, KOTLIN_TOKENS);
    const kotlinBefore = readFileSync(kotlin, "utf8");
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect(change.status).toBe("token");
    const packet = await api.changeResultPacket(s, change.id);
    const error = await api.changeGreenLight(s, change.id, packet.hash, { key: expert }).then(() => undefined, (e: Error) => e);
    const after = loadChange(s.root, change.id);
    console.log("[C-1 (C-1a)] any person: error:", error?.message, "; applied:", after.result?.applied, "; android Kotlin changed:", readFileSync(kotlin, "utf8") !== kotlinBefore);

    // The same flow, by the owner, with the second target failing while the Result applies: the project is left as it was.
    const t = copy();
    const { session, arm } = failingSecondTarget(t);
    const second = api.changeStart(t.root, { mode: "code", target: "ios", diff: editToken(t.root) }, NOW());
    const staged = await api.changeResultPacket(t, second.id);
    const before = tree(t.root, ["generated", ".sherpa/approvals", ".sherpa/ir"]);
    arm();
    const failed = await api.changeGreenLight(session, second.id, staged.hash, { key: OWNER }).then(() => undefined, (e: Error) => e);
    const now = tree(t.root, ["generated", ".sherpa/approvals", ".sherpa/ir"]);
    const changed = Object.keys({ ...before, ...now }).filter((p) => before[p] !== now[p]);
    console.log("[C-1 (C-1a)] second target failing: error:", failed?.message, "; files changed:", JSON.stringify(changed));

    expect(error, "a token Result by any person applies").toBeUndefined();
    expect(after.result?.applied).toBe(true);
    expect(readFileSync(kotlin, "utf8"), "the other target was regenerated").not.toBe(kotlinBefore);
    expect(failed, "the injected failure stops the Result").toBeDefined();
    expect(changed, "a Result that failed on its second target changed the project").toEqual([]);
  }, LONG);

  // Fixed by S1-01 (no roles, 0178) and S1-02 (the Result applies in a copy, then one journaled swap).
  it("C-1 (audit test C-1b): a backport flow by any person reaches done; with a failure after the first freeze, nothing is applied", async () => {
    const answers = () => {
      script = {
        "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
        "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      };
    };
    /** A backport of the hand edit, by `key`, up to its Result packet. */
    const toResult = async (s: S & { tools: FakeTools }, key: string) => {
      probeOn(s);
      const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root) }, NOW());
      const read = await api.changeRead(s, change.id);
      for (const q of read.kept) api.changeAnswer(s.root, change.id, q.id, "Yes, keep it", NOW());
      api.changeIntent(s.root, change.id, INTENT, { key }, NOW());
      await api.changeScenarios(s, change.id);
      api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, key, NOW());
      await api.changeRevise(s, change.id);
      expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("ready");
      return { change, packet: await api.changeResultPacket(s, change.id) };
    };
    answers();
    const s = copy();
    const expert = iosExpert(s.root);
    const one = await toResult(s, expert);
    const error = await api.changeGreenLight(s, one.change.id, one.packet.hash, { key: expert }).then(() => undefined, (e: Error) => e);
    const after = loadChange(s.root, one.change.id);
    console.log("[C-1 (C-1b)] any person: error:", error?.message, "; result:", JSON.stringify(after.result && { by: after.result.by, applied: after.result.applied }), "; status:", after.status);

    // The owner's backport, with the second target failing after the drafts are frozen: nothing applied, nothing frozen.
    answers();
    const t = copy();
    const two = await toResult(t, OWNER);
    const { session, arm } = failingSecondTarget(t);
    const before = tree(t.root, ["generated", ".sherpa/approvals", ".sherpa/ir"]);
    arm();
    const failed = await api.changeGreenLight(session, two.change.id, two.packet.hash, { key: OWNER }).then(() => undefined, (e: Error) => e);
    const now = tree(t.root, ["generated", ".sherpa/approvals", ".sherpa/ir"]);
    const changed = Object.keys({ ...before, ...now }).filter((p) => before[p] !== now[p]);
    console.log("[C-1 (C-1b)] failure after the first freeze: error:", failed?.message, "; files changed:", JSON.stringify(changed), "; status:", loadChange(t.root, two.change.id).status);

    expect(error, "the backport Result of any person applies").toBeUndefined();
    expect(after.result?.applied).toBe(true);
    expect(failed, "the injected failure stops the Result").toBeDefined();
    expect(changed, "a Result that failed after its first freeze left changes in the project").toEqual([]);
  }, LONG);
});

describe("F2: a person's hand edit in an in-place flow B is not protected", () => {
  // Fixed by S1-05: an in-place code flow holds its files until its Result or close.
  it("C-2 (audit test C-2a): `generate` (or another flow's Result) leaves the held edit of an open code flow as the person wrote it (S1-05)", async () => {
    const s = copy();
    script = {};
    const diff = editByHand(s.root, "// the person's own line");
    const change = flowStart(s.root, { mode: "code", target: "ios", diff }, NOW());
    expect(change.status).toBe("open");
    // Since S1-05 the flow holds its file: drift says `in-change` (it said `edited` when the audit was written).
    expect(api.driftCheck(s.root).entries?.some?.((e: any) => e.path.endsWith(MODEL) && (e.state === "edited" || e.state === "in-change")) ?? true).toBe(true);
    await api.generateRun(s, "ios");
    const now = readFileSync(join(s.root, GEN, MODEL), "utf8");
    console.log("[C-2 (C-2a)] edit still on disk:", now.includes("// the person's own line"), "; diff.patch still has it:", readDiff(s.root, change.id).includes("the person's own line"), "; flow status:", flowStatus(s.root, change.id, NOW()).step);
    expect(now, "the open flow's edit was overwritten while the flow still names it").toContain("// the person's own line");
  }, LONG);

  // Fixed by S1-05: an in-place code flow holds its files until its Result or close.
  it("C-2 (audit test C-2b): a neutral flow's `discarded` Result reverts only its own files, not another undeclared edit of its target (S1-05)", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    // Another edit on the same target, not part of this change (another person's work, or the start of another flow).
    editFile(s.root, OTHER_MODEL, (b) => `${b}\n// someone else's work in progress\n`);
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("neutral");
    const packet = await api.changeResultPacket(s, change.id, { fate: "discarded" });
    console.log("[C-2 (C-2b)] files the packet names:", JSON.stringify(packet.result.files));
    await api.changeGreenLight(s, change.id, packet.hash, { fate: "discarded", key: OWNER });
    const other = readFileSync(join(s.root, GEN, OTHER_MODEL), "utf8");
    console.log("[C-2 (C-2b)] other edit survived:", other.includes("someone else's work in progress"));
    expect(other, "a file the Result packet did not name was reverted").toContain("someone else's work in progress");
  }, LONG);
});

describe("F4: an exception `freeze` on code with no draft", () => {
  // Fixed by S1-06: with no draft, `freeze` makes the flow neutral (it said `ready`), and the packet says what becomes of each file.
  it("C-6 (audit test C-4): the edit of a domain file goes to an exception; `freeze` with no draft makes it neutral, and the packet never says `absorbed` of an edit it reverts (S1-06)", async () => {
    const s = copy();
    script = {};
    const diff = editFile(s.root, DOMAIN_MODEL, (b) => `${b}\n// a person's fix in the domain\n`);
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff }, NOW());
    expect(change.status).toBe("exception");
    api.changeDecide(s.root, change.id, "freeze", OWNER, NOW());
    expect(loadChange(s.root, change.id).status).toBe("neutral");
    const packet = await api.changeResultPacket(s, change.id);
    console.log("[C-6 (C-4)] packet fate:", packet.result.fate, "; text says absorbed:", /is absorbed/.test(packet.text), "; g2:", packet.result.g2.length);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    const now = readFileSync(join(s.root, GEN, DOMAIN_MODEL), "utf8");
    console.log("[C-6 (C-4)] edit still on disk:", now.includes("a person's fix in the domain"), "; outcome:", loadChange(s.root, change.id).outcome);
    expect(now.includes("a person's fix in the domain") || packet.result.fate !== "absorbed", "the packet said the edit is absorbed, and it was reverted").toBe(true);
  }, LONG);
});

describe("F7: the flow facade deadlocks when the staged Result packet goes stale", () => {
  // Fixed by S1-07: a stale packet is dropped with the rule packet/stale, and flow.next stages a new one.
  it("C-5 (audit test C-7): anything that changes the Result between packet and signature drops the packet, and `flow.next` stages a new one that can be signed", async () => {
    const s = copy();
    script = {};
    const change = flowStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect((await flowNext(s, change.id)).ran).toBe("green-light-packet");
    const asked = flowStatus(s.root, change.id, NOW());
    expect(asked.waiting).toMatchObject({ what: "green-light" });
    // The code of the other target changes under the packet (a person's module edited, a pull, ...): the packet is stale.
    const store = join(s.root, "native/android/notestore/src/main/kotlin/notestore/JsonFileNoteStore.kt");
    writeFileSync(store, `${readFileSync(store, "utf8")}\n// edited while the green light waited\n`);
    const error = await flowGreenLight(s, change.id, asked.waiting!.packet!, { key: OWNER }).then(() => undefined, (e: Error) => e);
    console.log("[C-5 (C-7)] approve error:", error?.message);
    const after = flowStatus(s.root, change.id, NOW());
    const next = await flowNext(s, change.id);
    console.log("[C-5 (C-7)] after: waiting", JSON.stringify(after.waiting), "next ran:", next.ran);
    expect(error).toBeDefined();
    expect(after.waiting?.packet === asked.waiting!.packet && next.ran === null, "the flow waits for a packet that can never be signed, and runs nothing to stage a new one").toBe(false);
    expect((error as Error & { rule?: string }).rule).toBe("packet/stale");
    expect(after).toMatchObject({ waiting: null, next: "green-light-packet" });
    expect(next.ran).toBe("green-light-packet");
    const restaged = flowStatus(s.root, change.id, NOW()).waiting!.packet!;
    expect(restaged).not.toBe(asked.waiting!.packet);
    await flowGreenLight(s, change.id, restaged, { key: OWNER });
    expect(loadChange(s.root, change.id).result).toMatchObject({ hash: restaged, applied: true });
  }, LONG);
});

describe("Rebase after an applied Result", () => {
  // Fixed by S1-08: the G2 approvals of what the flow froze stay, and the rebase asks for the Result again.
  it("C-3 (audit test C-8): a spec flow whose base moves after its Result was applied can be rebased and finished", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    const atResult = await drive(s, started.id, { until: (st) => st.change.status === "result" });
    expect(atResult.last.change.result?.applied).toBe(true);
    // Another IR is frozen under the flow, by a version the flow did not make (another flow's Result, a merge of main, ...).
    const frozenDir = join(s.root, ".sherpa/ir/frozen/notes.domain");
    const other = parse(readFileSync(join(frozenDir, "0.1.0.yaml"), "utf8")) as Record<string, unknown> & { frozen: { hash: string } };
    other["version"] = "0.1.1";
    other.frozen.hash = irHash(other);
    writeFileSync(join(frozenDir, "0.1.1.yaml"), stringify(other));
    const behind = flowStatus(s.root, started.id, NOW());
    expect(behind.behind, "a read says the flow is behind (S1-03: it records nothing)").toBeDefined();
    const rebased = api.changeRebase(s.root, started.id, NOW());
    const g2 = (rebased.voided ?? []).flatMap((v) => v.approvals ?? []).filter((a) => a.startsWith("G2-"));
    console.log("[C-3 (C-8)] voided G2 approvals of versions that stay frozen:", g2);
    expect(g2).toEqual([]);
    expect(rebased.status).toBe("ready");
    const seen: string[] = [];
    let last = flowStatus(s.root, started.id, NOW());
    let error: Error | undefined;
    try {
      const out = await drive(s, started.id);
      last = out.last;
      seen.push(...out.phases);
    } catch (e) {
      error = e as Error;
      last = flowStatus(s.root, started.id, NOW());
    }
    console.log("[C-3 (C-8)] after rebase:", error?.message, "| phase", last.phase, last.step, last.change.status, "| frozen file still frozen:", Workspace.load(s.root).file("notes.feature")!.data["status"]);
    const frozenApproval = String((Workspace.load(s.root).file("notes.feature")!.data["frozen"] as any)?.approval);
    console.log("[C-3 (C-8)] notes.feature's frozen.approval:", frozenApproval, "exists in approvals/:", existsSync(join(s.root, ".sherpa/approvals", `${frozenApproval}.yaml`)));
    expect(last.change.status, "the flow can be finished after a rebase").toBe("done");
    expect(existsSync(join(s.root, ".sherpa/approvals", `${frozenApproval}.yaml`)), "the frozen version's approval has its record").toBe(true);
    expect(api.status(s.root)["unapproved"]).toBeUndefined();
  }, LONG);
});

describe("F3 (known, skipped in test/change.test.ts)", () => {
  // Fixed by S1-11 (and the upstream skip in test/change.test.ts with it).
  it("C-9 (audit test C-3): a spec flow from an intent whose scenario writer keeps no scenario waits for a person instead of failing at every step", async () => {
    const s = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [] } }) };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    expect((await flowNext(s, started.id)).ran).toBe("scenarios");
    const st = flowStatus(s.root, started.id, NOW());
    const next = await flowNext(s, started.id).then((r) => r.ran, (e: Error) => `threw: ${e.message}`);
    const next2 = await flowNext(s, started.id).then((r) => r.ran, (e: Error) => `threw: ${e.message}`);
    console.log("[C-9 (C-3)] status:", st.phase, st.step, JSON.stringify(st.waiting), "| next:", next, "| next again:", next2);
    expect(st.waiting, "a person is asked for something").not.toBeNull();
    // Fixed by S1-11: the person says the intent again, nothing fails meanwhile, and the answer opens a new round.
    expect(st.waiting).toMatchObject({ who: "person", what: "intent", act: "flow.intent", questions: [{ by: "stall" }] });
    expect([next, next2]).toEqual([null, null]);
    api.changeIntent(s.root, started.id, "After a failed save, typing in the title hides the failure notice.", { key: OWNER }, NOW());
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ step: "scenarios", next: "scenarios" });
    expect(loadChange(s.root, started.id).rounds).toHaveLength(2);
  }, LONG);
});

describe("F5: a worktree flow starts from HEAD, but its base from the working tree", () => {
  // Fixed by S1-10: a worktree is refused while frozen work is not committed (the plan's first acceptable outcome), and a
  // worktree flow leaves a stub in the main tree, so its ID is not given again.
  it("C-8 (audit test C-5): a worktree flow is refused over uncommitted frozen work; once committed it starts not behind, and the main tree does not reuse its CH-n (S1-10)", async () => {
    const s = copy();
    script = {};
    git(s.root, "init", "-q", "-b", "main");
    git(s.root, "add", "-A");
    git(s.root, "commit", "-qm", "base");
    // Uncommitted frozen work in the main tree (a Result applied and not yet committed).
    const frozenDir = join(s.root, ".sherpa/ir/frozen/notes.domain");
    const other = parse(readFileSync(join(frozenDir, "0.1.0.yaml"), "utf8")) as Record<string, unknown> & { frozen: { hash: string } };
    other["version"] = "0.1.1";
    other.frozen.hash = irHash(other);
    writeFileSync(join(frozenDir, "0.1.1.yaml"), stringify(other));
    const wt = join(mkdtempSync(join(tmpdir(), "sherpa-audit-wt-")), "wt");
    // A real diff (the engine's own unifiedDiff gives a phantom last line that git apply refuses near the end of a file: C-12).
    writeFileSync(join(s.root, GEN, TOKENS), readFileSync(join(s.root, GEN, TOKENS), "utf8").replace("duration: 0.3)", "duration: 0.25)"));
    const diff = `${git(s.root, "diff", "--relative=generated/ios", "--", `${GEN}/${TOKENS}`)}\n`;
    git(s.root, "checkout", "--", `${GEN}/${TOKENS}`);
    // The uncommitted freeze would not be in the worktree: the start is refused, and says why.
    expect(() => flowStart(s.root, { mode: "code", target: "ios", diff, worktree: wt }, NOW())).toThrow(/not committed: \.sherpa\/ir\/frozen\/notes\.domain\/0\.1\.1\.yaml/);
    // Committed, the flow starts with the worktree's base, and the main tree keeps its stub.
    git(s.root, "add", "-A");
    git(s.root, "commit", "-qm", "the freeze");
    const change = flowStart(s.root, { mode: "code", target: "ios", diff, worktree: wt }, NOW());
    const st = flowStatus(wt, change.id, NOW());
    console.log("[C-8 (C-5)] worktree flow:", change.id, st.change.status, st.behind);
    // The main tree does not see the worktree's flow: the same ID, on the same IR, is given again.
    // Since S1-10 the stub holds the flow's IR in the main tree too, so a second flow on it is refused: the question is the ID
    // the main tree gives next (the sample has one feature, the only IR a spec flow starts on).
    const again = { id: nextChangeId(s.root) };
    console.log("[C-8 (C-5)] the main tree's next ID:", again.id, "while", change.id, "on", st.change.ir, "is open in the worktree");
    expect(st.change.status, "a flow just started is not behind").not.toBe("behind");
    expect(again.id, "two open flows share an ID").not.toBe(change.id);
  }, LONG);
});

describe("A read that writes, during a long write", () => {
  // Fixed by S1-03: a read writes nothing, and the Result writes what it froze as it freezes it.
  it("C-4 (audit test C-9): `flow.status` (reads: true, answered at once beside the queue) during a signed Result neither makes the flow behind nor deletes its Behavior", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    const asked = (await drive(s, started.id, { until: (st) => st.waiting?.what === "green-light" })).last;
    expect(loadChange(s.root, started.id).rounds[0]!.behavior).toBeDefined();
    // The IDE polls flow.status while flow.approve runs (the server answers reads at once, between the awaits of the write).
    // signResult stages again first (two "generate" parts, in a throwaway copy), then applies: the poll is at the third, once
    // the drafts are frozen in the project and before the Result's end writes `made`.
    let polled: string | undefined;
    let generates = 0;
    const session = { ...s, onProgress: (p: any) => { if (p.step === "generate" && ++generates === 3) polled = flowStatus(s.root, started.id, NOW()).change.status; } };
    await flowGreenLight(session, started.id, asked.waiting!.packet!, { key: OWNER });
    const after = loadChange(s.root, started.id);
    console.log("[C-4 (C-9)] status seen by the poll:", polled, "| after:", after.status, "| behavior kept:", after.rounds[0]!.behavior !== undefined, "| voided:", JSON.stringify(after.voided?.map((v) => v.what)), "| before:", after.before);
    expect(polled, "a poll during the Result sees the flow behind its own freezes").not.toBe("behind");
    expect(after.rounds[0]!.behavior, "the signed Behavior was deleted from the record").toBeDefined();
  }, LONG);
});

describe("One IR, one open flow", () => {
  // Fixed by S1-09: a flow holds its IR until it is done or closed.
  it("C-7 (audit test C-10): a flow waiting for its Result (ready) holds its IR: a second flow, or a direct freeze, on the same draft is refused", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const x = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    await drive(s, x.id, { until: (st) => st.waiting?.what === "green-light" });
    expect(loadChange(s.root, x.id).status).toBe("ready");
    const second = (() => {
      try {
        return flowStart(s.root, { mode: "spec", irs: ["notes.feature"] }, NOW());
      } catch (e) {
        return e as Error;
      }
    })();
    console.log("[C-7 (C-10)] second flow on the same draft:", second instanceof Error ? `refused: ${second.message}` : `${second.id} ${second.entry} ${second.status}`);
    expect(second, "a second flow opened on the draft of a flow waiting for its Result").toBeInstanceOf(Error);
    await expect(freezeAs(s, "notes.feature"), "a direct freeze of a held draft").rejects.toThrow(/held by the change/);
  }, LONG);
});
