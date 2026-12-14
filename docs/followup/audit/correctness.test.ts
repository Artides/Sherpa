import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../../src/core/api.js";
import { loadChange, readDiff } from "../../src/core/backport/change.js";
import { unifiedDiff } from "../../src/core/backport/diff.js";
import { flowApprove, flowNext, flowStart, flowStatus } from "../../src/core/flow/flow.js";
import { runScenarios } from "../../src/core/interpreter/run.js";
import { irHash } from "../../src/core/ir/link.js";
import type { ScriptedAnswer } from "../../src/core/model/scripted.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import { Workspace } from "../../src/core/workspace.js";
import { fakeTools, frozenSample, type FakeTools } from "../support/code-side.js";
import { drive } from "../support/flow.js";
import { OWNER, PEOPLE, approveAs, proposal } from "../support/signers.js";
import { NOW, freeze } from "../support/stand-in.js";

/**
 * Audit of the correctness of the flows (2026-12-14). Each test states a behaviour the engine SHOULD have; a failing test is a
 * finding of the report /home/claude/reports/correctness.md. Harness copied from test/change.test.ts.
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

describe("F1: the Result is signed before anyone checks that the signer may give the gate approvals it carries", () => {
  it("C-1a: a token Result signed by the iOS platform expert is refused BEFORE anything is signed or written", async () => {
    const s = copy();
    script = {};
    const expert = iosExpert(s.root);
    const kotlin = join(s.root, "generated/android/notes-feature/src/main/kotlin/generated/notes/feature/MotionTokens.kt");
    const kotlinBefore = readFileSync(kotlin, "utf8");
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect(change.status).toBe("token");
    const packet = await api.changeResultPacket(s, change.id);
    const approvalsBefore = readdirSync(join(s.root, ".sherpa/approvals")).length;
    const error = await api.changeResult(s, change.id, packet.hash, { key: expert }).then(() => undefined, (e: Error) => e);
    // Whatever the engine decides, it must decide it before signing: a refused Result leaves no signed record and no write.
    console.log("[C-1a] error:", error?.message);
    const after = loadChange(s.root, change.id);
    console.log("[C-1a] result record:", JSON.stringify(after.result && { by: after.result.by, applied: after.result.applied, approvals: after.result.approvals }));
    console.log("[C-1a] android Kotlin changed:", readFileSync(kotlin, "utf8") !== kotlinBefore, "approvals added:", readdirSync(join(s.root, ".sherpa/approvals")).length - approvalsBefore);
    if (error) {
      expect(after.result, "a signed Result record was left behind by a Result that could not be applied").toBeUndefined();
      expect(readFileSync(kotlin, "utf8"), "the other target's code was rewritten by a Result that then failed").toBe(kotlinBefore);
      expect(readdirSync(join(s.root, ".sherpa/approvals")).length, "approvals were recorded by a Result that then failed").toBe(approvalsBefore);
    }
  }, LONG);

  it("C-1b: a backport Result signed by the iOS platform expert fails at G2 right after the signature", async () => {
    const s = copy();
    const expert = iosExpert(s.root);
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root) }, NOW());
    const read = await api.changeRead(s, change.id);
    for (const q of read.kept) api.changeAnswer(s.root, change.id, q.id, "Yes, keep it", NOW());
    // The iOS expert may give the intent and sign Behavior (changeRoles): the flow lets them go all the way to the Result.
    api.changeIntent(s.root, change.id, INTENT, { key: expert }, NOW());
    await api.changeScenarios(s, change.id);
    api.changeBehavior(s.root, change.id, api.changeBehaviorPacket(s.root, change.id).hash, expert, NOW());
    await api.changeRevise(s, change.id);
    expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("ready");
    const packet = await api.changeResultPacket(s, change.id);
    const error = await api.changeResult(s, change.id, packet.hash, { key: expert }).then(() => undefined, (e: Error) => e);
    console.log("[C-1b] error:", error?.message);
    const after = loadChange(s.root, change.id);
    console.log("[C-1b] result record:", JSON.stringify(after.result && { by: after.result.by, applied: after.result.applied }));
    expect(error, "the Result of an expert who may sign it should apply, or be refused before signing").toBeDefined();
    expect(after.result, "a signed Result record was left behind by a Result the signer could never apply").toBeUndefined();
  }, LONG);
});

describe("F2: a person's hand edit in an in-place flow B is not protected", () => {
  it("C-2a: `generate` (or another flow's Result) overwrites the edit of an open code flow from the cache", async () => {
    const s = copy();
    script = {};
    const diff = editByHand(s.root, "// the person's own line");
    const change = flowStart(s.root, { mode: "code", target: "ios", diff }, NOW());
    expect(change.status).toBe("open");
    expect(api.driftCheck(s.root).entries?.some?.((e: any) => e.path.endsWith(MODEL) && e.state === "edited") ?? true).toBe(true);
    await api.generateRun(s, "ios");
    const now = readFileSync(join(s.root, GEN, MODEL), "utf8");
    console.log("[C-2a] edit still on disk:", now.includes("// the person's own line"), "; diff.patch still has it:", readDiff(s.root, change.id).includes("the person's own line"), "; flow status:", flowStatus(s.root, change.id, NOW()).step);
    expect(now, "the open flow's edit was overwritten while the flow still names it").toContain("// the person's own line");
  }, LONG);

  it("C-2b: a neutral flow's `discarded` Result reverts every undeclared edit of its target, not only its own files", async () => {
    const s = copy();
    script = {};
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editByHand(s.root, "// tidier") }, NOW());
    // Another edit on the same target, not part of this change (another person's work, or the start of another flow).
    editFile(s.root, OTHER_MODEL, (b) => `${b}\n// someone else's work in progress\n`);
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect((await api.changeCheck(s, change.id, s.tools.exec)).status).toBe("neutral");
    const packet = await api.changeResultPacket(s, change.id, { fate: "discarded" });
    console.log("[C-2b] files the packet names:", JSON.stringify(packet.result.files));
    await api.changeResult(s, change.id, packet.hash, { fate: "discarded", key: OWNER });
    const other = readFileSync(join(s.root, GEN, OTHER_MODEL), "utf8");
    console.log("[C-2b] other edit survived:", other.includes("someone else's work in progress"));
    expect(other, "a file the Result packet did not name was reverted").toContain("someone else's work in progress");
  }, LONG);
});

describe("F4: an exception `freeze` on code with no draft", () => {
  it("C-4: the edit of a domain file goes to an exception; `freeze` makes it ready, the packet says `absorbed`, and the edit is silently reverted", async () => {
    const s = copy();
    script = {};
    const diff = editFile(s.root, DOMAIN_MODEL, (b) => `${b}\n// a person's fix in the domain\n`);
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff }, NOW());
    expect(change.status).toBe("exception");
    api.changeDecide(s.root, change.id, "freeze", OWNER, NOW());
    expect(loadChange(s.root, change.id).status).toBe("ready");
    const packet = await api.changeResultPacket(s, change.id);
    console.log("[C-4] packet fate:", packet.result.fate, "; text says absorbed:", /is absorbed/.test(packet.text), "; g2:", packet.result.g2.length);
    await api.changeResult(s, change.id, packet.hash, { key: OWNER });
    const now = readFileSync(join(s.root, GEN, DOMAIN_MODEL), "utf8");
    console.log("[C-4] edit still on disk:", now.includes("a person's fix in the domain"), "; outcome:", loadChange(s.root, change.id).outcome);
    expect(now.includes("a person's fix in the domain") || packet.result.fate !== "absorbed", "the packet said the edit is absorbed, and it was reverted").toBe(true);
  }, LONG);
});

describe("F7: the flow facade deadlocks when the staged Result packet goes stale", () => {
  it("C-7: anything that changes the Result between packet and signature leaves `flow.status` waiting for a hash nobody can sign, and `flow.next` runs nothing", async () => {
    const s = copy();
    script = {};
    const change = flowStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect((await flowNext(s, change.id)).ran).toBe("result-packet");
    const asked = flowStatus(s.root, change.id, NOW());
    expect(asked.waiting).toMatchObject({ what: "approve", approve: "result" });
    // One G3 approval of the other target goes away (voided by someone else's rebase, removed by hand, ...): the packet is stale.
    const dir = join(s.root, ".sherpa/approvals");
    const gone = readdirSync(dir).find((n) => n.startsWith("G3-notes.domain@android-"))!;
    rmSync(join(dir, gone));
    const error = await flowApprove(s, change.id, asked.waiting!.packet!, { key: OWNER }).then(() => undefined, (e: Error) => e);
    console.log("[C-7] approve error:", error?.message);
    const after = flowStatus(s.root, change.id, NOW());
    const next = await flowNext(s, change.id);
    console.log("[C-7] after: waiting", JSON.stringify(after.waiting), "next ran:", next.ran);
    expect(error).toBeDefined();
    expect(after.waiting?.packet === asked.waiting!.packet && next.ran === null, "the flow waits for a packet that can never be signed, and runs nothing to stage a new one").toBe(false);
  }, LONG);
});

describe("Rebase after an applied Result", () => {
  it("C-8: a spec flow whose base moves after its Result was applied can be rebased and finished", async () => {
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
    expect(behind.change.status).toBe("behind");
    const g2 = (behind.change.voided ?? []).flatMap((v) => v.approvals ?? []).filter((a) => a.startsWith("G2-"));
    console.log("[C-8] voided G2 approvals of versions that stay frozen:", g2);
    api.changeRebase(s.root, started.id, NOW());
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
    console.log("[C-8] after rebase:", error?.message, "| phase", last.phase, last.step, last.change.status, "| frozen file still frozen:", Workspace.load(s.root).file("notes.feature")!.data["status"]);
    const frozenApproval = String((Workspace.load(s.root).file("notes.feature")!.data["frozen"] as any)?.approval);
    console.log("[C-8] notes.feature's frozen.approval:", frozenApproval, "exists in approvals/:", existsSync(join(s.root, ".sherpa/approvals", `${frozenApproval}.yaml`)));
    expect(last.change.status, "the flow can be finished after a rebase").toBe("done");
  }, LONG);
});

describe("F3 (known, skipped in test/change.test.ts)", () => {
  it("C-3: a spec flow from an intent whose scenario writer keeps no scenario waits for a person instead of failing at every step", async () => {
    const s = copy();
    script = { "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [] } }) };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    expect((await flowNext(s, started.id)).ran).toBe("scenarios");
    const st = flowStatus(s.root, started.id, NOW());
    const next = await flowNext(s, started.id).then((r) => r.ran, (e: Error) => `threw: ${e.message}`);
    const next2 = await flowNext(s, started.id).then((r) => r.ran, (e: Error) => `threw: ${e.message}`);
    console.log("[C-3] status:", st.phase, st.step, JSON.stringify(st.waiting), "| next:", next, "| next again:", next2);
    expect(st.waiting, "a person is asked for something").not.toBeNull();
  }, LONG);
});

describe("F5: a worktree flow starts from HEAD, but its base from the working tree", () => {
  it("C-5: uncommitted frozen work makes a worktree flow behind at once, and the worktree's CH-n is reused in the main tree", async () => {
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
    const change = flowStart(s.root, { mode: "code", target: "ios", diff, worktree: wt }, NOW());
    const st = flowStatus(wt, change.id, NOW());
    console.log("[C-5] worktree flow:", change.id, st.change.status, st.behind);
    // The main tree does not see the worktree's flow: the same ID, on the same IR, is given again.
    const again = flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    console.log("[C-5] main-tree flow:", again.id, "on", again.ir, "while", change.id, "on", st.change.ir, "is open in the worktree");
    expect(st.change.status, "a flow just started is not behind").not.toBe("behind");
    expect(again.id, "two open flows share an ID").not.toBe(change.id);
  }, LONG);
});

describe("A read that writes, during a long write", () => {
  it("C-9: `flow.status` (reads: true, answered at once beside the queue) during a signed Result makes the flow behind and deletes its Behavior", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    const asked = (await drive(s, started.id, { until: (st) => st.waiting?.approve === "result" })).last;
    expect(loadChange(s.root, started.id).rounds[0]!.behavior).toBeDefined();
    // The IDE polls flow.status while flow.approve runs (the server answers reads at once, between the awaits of the write).
    // signResult stages again first (two "generate" parts, in a throwaway copy), then applies: the poll is at the third, once
    // the drafts are frozen in the project and before the Result's end writes `made`.
    let polled: string | undefined;
    let generates = 0;
    const session = { ...s, onProgress: (p: any) => { if (p.step === "generate" && ++generates === 3) polled = flowStatus(s.root, started.id, NOW()).change.status; } };
    await flowApprove(session, started.id, asked.waiting!.packet!, { key: OWNER });
    const after = loadChange(s.root, started.id);
    console.log("[C-9] status seen by the poll:", polled, "| after:", after.status, "| behavior kept:", after.rounds[0]!.behavior !== undefined, "| voided:", JSON.stringify(after.voided?.map((v) => v.what)), "| before:", after.before);
    expect(polled, "a poll during the Result sees the flow behind its own freezes").not.toBe("behind");
    expect(after.rounds[0]!.behavior, "the signed Behavior was deleted from the record").toBeDefined();
  }, LONG);
});

describe("One IR, one open flow", () => {
  it("C-10: a flow waiting for its Result (ready) does not hold its IR: a second flow opens on the same draft", async () => {
    const s = copy();
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
    };
    probeOn(s);
    const x = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW());
    await drive(s, x.id, { until: (st) => st.waiting?.approve === "result" });
    expect(loadChange(s.root, x.id).status).toBe("ready");
    const second = (() => {
      try {
        return flowStart(s.root, { mode: "spec", irs: ["notes.feature"] }, NOW());
      } catch (e) {
        return e as Error;
      }
    })();
    console.log("[C-10] second flow on the same draft:", second instanceof Error ? `refused: ${second.message}` : `${second.id} ${second.entry} ${second.status}`);
    expect(second, "a second flow opened on the draft of a flow waiting for its Result").toBeInstanceOf(Error);
  }, LONG);
});
