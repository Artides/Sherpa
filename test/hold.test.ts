import { execFileSync } from "node:child_process";
import { appendFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { loadChange, nextChangeId, saveChange } from "../src/core/backport/change.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { flowNext, flowStart, flowStatus } from "../src/core/flow/flow.js";
import { loadHand } from "../src/core/hand/record.js";
import { packetText } from "../src/core/change/packets.js";
import { RpcServer } from "../src/server/rpc.js";
import { Workspace } from "../src/core/workspace.js";
import { fakeTools, frozenSample, type FakeTools } from "./support/code-side.js";
import { OWNER, approveAs } from "./support/signers.js";
import { NOW, freeze } from "./support/stand-in.js";

/**
 * The person's files of an in-place code flow are held from its start until its Result or its close (S1-05, C-2): `generate`
 * and another flow's Result leave them alone, a Result restores only its own files, and a step that reads the code waits when
 * the edit changed since the flow started.
 */

const LONG = 900_000;
const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const OTHER_MODEL = "Sources/NotesDomain/NoteInvariants.swift";
type S = Awaited<ReturnType<typeof frozenSample>>;

let base: S;

beforeAll(async () => {
  base = await frozenSample(() => undefined);
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(base, "G3", `${ir}@${target}`);
}, LONG);

function copy(): S & { tools: FakeTools } {
  const root = mkdtempSync(join(tmpdir(), "sherpa-hold-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S & { tools: FakeTools };
}

function edit(root: string, rel: string, line: string): string {
  const path = join(root, GEN, rel);
  const before = readFileSync(path, "utf8");
  const after = `${before}\n${line}\n`;
  writeFileSync(path, after);
  return unifiedDiff(rel, before, after);
}

describe("S1-05: an in-place code flow holds its files", () => {
  it("the flow's model file is declared in-change at its start, and `generate` leaves it alone", async () => {
    const s = copy();
    const change = flowStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, MODEL, "// mine") }, NOW());
    expect(Object.keys(change.held ?? {})).toEqual([MODEL]);
    expect(loadHand(s.root, "ios").declared[MODEL]?.note).toBe(`held by ${change.id}`);
    const run = await api.generateRun(s, "ios");
    expect(run.irs.flatMap((r: any) => r.units ?? []).find((u: any) => u.path === MODEL)?.how ?? "in-change").toBe("in-change");
    expect(readFileSync(join(s.root, GEN, MODEL), "utf8")).toContain("// mine");
  }, LONG);

  it("a discarded Result of flow Y restores Y's file and does not touch flow X's held file", async () => {
    const s = copy();
    const x = flowStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, OTHER_MODEL, "// X's work") }, NOW());
    const y = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, MODEL, "// tidier") }, NOW());
    api.changeIntent(s.root, y.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    expect((await api.changeCheck(s, y.id, s.tools.exec)).status).toBe("neutral");
    const packet = await api.changeResultPacket(s, y.id, { fate: "discarded" });
    await api.changeGreenLight(s, y.id, packet.hash, { fate: "discarded", key: OWNER });
    expect(readFileSync(join(s.root, GEN, MODEL), "utf8")).not.toContain("// tidier");
    expect(readFileSync(join(s.root, GEN, OTHER_MODEL), "utf8")).toContain("// X's work");
    const hand = loadHand(s.root, "ios");
    expect(hand.declared[MODEL], "Y let go of its file").toBeUndefined();
    expect(hand.declared[OTHER_MODEL]?.note).toBe(`held by ${x.id}`);
  }, LONG);

  it("editing the held file after the start makes the step that reads the code wait, and confirm goes on", async () => {
    const s = copy();
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, MODEL, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    edit(s.root, MODEL, "// and one more line, after the start");
    const status = flowStatus(s.root, change.id, NOW());
    expect(status.step).toBe("edit-changed");
    expect(status.waiting).toMatchObject({ who: "person", what: "unblock", act: "flow.next" });
    expect(status.waiting?.why).toMatch(/your edit changed since the flow started/);
    // The advanced method refuses, exit 5.
    await expect(api.changeCheck(s, change.id, s.tools.exec)).rejects.toMatchObject({ rule: "edit/changed" });
    // flow.next without confirm runs nothing.
    expect((await flowNext({ ...s, exec: s.tools.exec }, change.id)).ran).toBeNull();
    const next = await flowNext({ ...s, exec: s.tools.exec }, change.id, { confirm: true });
    expect(next.ran).toBe("check");
    expect(loadChange(s.root, change.id).status).toBe("neutral");
  }, LONG);
});

describe("S1-06: an exception freeze and a Result say what becomes of each file", () => {
  const DOMAIN_MODEL = "Sources/NotesDomain/NoteLifecycle.swift";

  it("freeze with no draft makes the flow neutral; set aside, the packet says the file is reverted", async () => {
    const s = copy();
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, DOMAIN_MODEL, "// a person's fix in the domain") }, NOW());
    expect(change.status).toBe("exception");
    expect(api.changeDecide(s.root, change.id, "freeze", OWNER, NOW())).toMatchObject({ status: "neutral", outcome: expect.stringMatching(/there is no draft/) });
    const packet = await api.changeResultPacket(s, change.id);
    expect(packet.result).toMatchObject({ fate: "discarded", fates: [{ path: DOMAIN_MODEL, fate: "reverted" }] });
    expect(packet.text).toMatch(/is set aside: the engine's file comes back/);
  }, LONG);

  it("kept on this platform, the packet says the file is kept", async () => {
    const s = copy();
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, DOMAIN_MODEL, "// a person's fix in the domain") }, NOW());
    api.changeDecide(s.root, change.id, "freeze", OWNER, NOW());
    const packet = await api.changeResultPacket(s, change.id, { fate: "platform-only", reason: "neutral" });
    expect(packet.result).toMatchObject({ fate: "platform-only", fates: [{ path: DOMAIN_MODEL, fate: "kept" }] });
  }, LONG);

  it("freeze on a spec flow's draft goes through Verify again", async () => {
    const s = copy();
    // A draft, the flow on it, and an exception packet waiting (as past the rounds the loop takes).
    api.irBump(s.root, "notes.feature", "minor");
    const started = api.changeStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    const record = loadChange(s.root, started.id);
    saveChange(s.root, { ...record, status: "exception", verify: { at: NOW().toISOString(), hash: "sha256:old", ok: false, blocking: [], advisory: [], machineMs: 0 } as any, exception: { hash: "sha256:exception", reasons: ["the rounds are spent"], at: NOW().toISOString() } as any });
    const decided = api.changeDecide(s.root, started.id, "freeze", OWNER, NOW());
    expect(decided).toMatchObject({ status: "revised", outcome: expect.stringMatching(/Verify again/) });
    expect(decided.verify).toBeUndefined();
    expect(flowStatus(s.root, started.id, NOW())).toMatchObject({ next: "verify" });
  }, LONG);
});

describe("S1-10: a worktree flow leaves a stub in the main tree", () => {
  const git = (root: string, ...args: string[]) => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });

  it("the stub says where the flow lives, holds its IR, and its ID is not given again", async () => {
    const s = copy();
    git(s.root, "init", "-q", "-b", "main");
    git(s.root, "add", "-A");
    git(s.root, "-c", "user.name=Sample Developer", "-c", "user.email=sample-developer@example.invalid", "commit", "-qm", "base");
    const wt = join(mkdtempSync(join(tmpdir(), "sherpa-hold-wt-")), "wt");
    const change = flowStart(s.root, { mode: "spec", ir: "notes.feature", worktree: wt }, NOW());
    const stub = loadChange(s.root, change.id);
    expect(stub).toMatchObject({ status: "elsewhere", worktree: wt });
    expect(loadChange(wt, change.id).status).not.toBe("elsewhere");
    const status = flowStatus(s.root, change.id, NOW());
    expect(status).toMatchObject({ step: "elsewhere", next: null, waiting: { what: "unblock" } });
    expect(status.waiting?.why).toContain(wt);
    expect(status.behind).toBeUndefined();
    // The main tree sees the flow: another one on the same IR is refused, and a new flow gets the next ID.
    expect(() => flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW())).toThrow(/has a change open already \(CH-\d+, elsewhere\)/);
    expect(nextChangeId(s.root)).not.toBe(change.id);
  }, LONG);
});

describe("S1-12: the packets a person is shown are kept with the flow", () => {
  it("a staged Result packet is kept by hash, read after a restart, and an unseen hash is refused", async () => {
    const s = copy();
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, MODEL, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    await api.changeCheck(s, change.id, s.tools.exec);
    const packet = await api.changeResultPacket(s, change.id, { fate: "discarded" });
    const file = join(s.root, ".sherpa/changes", change.id, "packets", `${packet.hash.replace(/^sha256:/, "")}.md`);
    expect(readFileSync(file, "utf8")).toBe(packet.text);
    // A server started afresh reads it (nothing in memory).
    const rpc = new RpcServer(s.root, { provider: s.provider, exec: s.tools.exec, now: NOW });
    const answer = (await rpc.handle(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "flow.packetText", params: { id: change.id, hash: packet.hash } }))) as any;
    expect(answer.result).toMatchObject({ id: change.id, hash: packet.hash, text: packet.text, object: { fate: "discarded", change: change.id } });
    // An act on a hash the flow never staged is refused, exit 5.
    await expect(api.changeGreenLight(s, change.id, "sha256:0000", { fate: "discarded", key: OWNER })).rejects.toMatchObject({ rule: "packet/unseen" });
    // The packet signed is the one kept: the applied Result renders from its file.
    await api.changeGreenLight(s, change.id, packet.hash, { fate: "discarded", key: OWNER });
    expect(packetText(s.root, change.id, loadChange(s.root, change.id).result!.hash).text).toBe(packet.text);
  }, LONG);
});

describe("S1-13: a token Result applies the person's values to the token file as it is then", () => {
  const TOKENS = "Sources/NotesFeature/MotionTokens.swift";
  const FILE = ".sherpa/tokens/motion.tokens.json";
  const editToken = (root: string): string => {
    const path = join(root, GEN, TOKENS);
    const before = readFileSync(path, "utf8");
    const after = before.replace("duration: 0.3)", "duration: 0.25)");
    writeFileSync(path, after);
    return unifiedDiff(TOKENS, before, after);
  };
  const tokens = (root: string): any => JSON.parse(readFileSync(join(root, FILE), "utf8"));
  const setTokens = (root: string, change: (t: any) => void): void => {
    const t = tokens(root);
    change(t);
    writeFileSync(join(root, FILE), `${JSON.stringify(t, null, 2)}\n`);
  };

  it("starting a token flow does not write the token file; another token changed meanwhile survives the Result", async () => {
    const s = copy();
    const before = readFileSync(join(s.root, FILE), "utf8");
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    expect(change.status).toBe("token");
    expect(readFileSync(join(s.root, FILE), "utf8"), "the proof is made in a copy").toBe(before);
    // Merged meanwhile: another token, and another value of the same token.
    setTokens(s.root, (t) => {
      t.motion.duration.standard.$value.value = 250;
      t.motion.transition.listToEdit.$value.delay.value = 50;
    });
    const packet = await api.changeResultPacket(s, change.id);
    await api.changeGreenLight(s, change.id, packet.hash, { key: OWNER });
    const after = tokens(s.root);
    expect(after.motion.transition.listToEdit.$value.duration).toEqual({ value: 250, unit: "ms" });
    expect(after.motion.transition.listToEdit.$value.delay.value).toBe(50);
    expect(after.motion.duration.standard.$value.value).toBe(250);
  }, LONG);

  it("a value the flow changed that changed again meanwhile is refused, and nothing is written", async () => {
    const s = copy();
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: editToken(s.root) }, NOW());
    setTokens(s.root, (t) => {
      t.motion.transition.listToEdit.$value.duration.value = 400;
    });
    const mid = readFileSync(join(s.root, FILE), "utf8");
    await expect(api.changeResultPacket(s, change.id)).rejects.toMatchObject({ rule: "token/changed" });
    expect(readFileSync(join(s.root, FILE), "utf8")).toBe(mid);
  }, LONG);
});

describe("S1-14: close takes the drafts back; park is a state a person resumes", () => {
  /** A spec flow on a draft of notes.feature, waiting on an exception packet. */
  function excepted(s: S): string {
    api.irBump(s.root, "notes.feature", "minor");
    const started = api.changeStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW());
    saveChange(s.root, { ...loadChange(s.root, started.id), status: "exception", exception: { hash: "sha256:exception", reasons: ["the rounds are spent"], at: NOW().toISOString() } as any });
    return started.id;
  }

  it("close takes the draft back to its last frozen version through a recorded operation, and lets go of the IR", async () => {
    const s = copy();
    const id = excepted(s);
    expect(Workspace.load(s.root).file("notes.feature")!.version).toBe("0.2.0");
    const closed = api.changeDecide(s.root, id, "close", OWNER, NOW());
    expect(closed).toMatchObject({ status: "closed", outcome: expect.stringMatching(/notes\.feature is back to 0\.1\.0/) });
    const file = Workspace.load(s.root).file("notes.feature")!;
    expect([file.version, file.data["status"]]).toEqual(["0.1.0", "frozen"]);
    // The chain of the file is whole: the replay gives the same bytes, and the check finds no hand edit.
    expect(api.irReplay(s.root, "notes.feature")).toMatchObject({ ok: true });
    expect(flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW()).id).not.toBe(id);
  }, LONG);

  it("park keeps the draft held; another flow is refused and names it; flow.next resumes it at its decision", async () => {
    const s = copy();
    const id = excepted(s);
    expect(api.changeDecide(s.root, id, "park", OWNER, NOW())).toMatchObject({ status: "parked", before: "exception" });
    expect(Workspace.load(s.root).file("notes.feature")!.version, "the draft stays").toBe("0.2.0");
    expect(() => flowStart(s.root, { mode: "spec", ir: "notes.feature" }, NOW())).toThrow(new RegExp(`${id}, parked`));
    expect(flowStatus(s.root, id, NOW())).toMatchObject({ step: "parked", waiting: { what: "resume", act: "flow.resume" } });
    const next = await flowNext({ ...s, exec: s.tools.exec }, id);
    expect(next.ran).toBe("resume");
    expect(next.status).toMatchObject({ step: "decide", waiting: { what: "decide", act: "flow.decide" } });
  }, LONG);
});

describe("S1-16: the running total is always shown; a cap stops only when the project sets one", () => {
  /** A priced model call in the flow's run log, as the runner records one. */
  const spend = (root: string, id: string, costUsd: number): void => {
    const path = join(root, ".sherpa/runs", `${id}.jsonl`);
    mkdirSync(join(root, ".sherpa/runs"), { recursive: true });
    appendFileSync(path, `${JSON.stringify({ event: "call", label: "scenario.propose:notes.feature", role: "scenario-writer", costUsd, cached: false, at: NOW().toISOString() })}\n`);
  };
  const neutral = (s: S & { tools: FakeTools }): string => {
    const change = api.changeStart(s.root, { mode: "code", target: "ios", diff: edit(s.root, MODEL, "// tidier") }, NOW());
    api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
    return change.id;
  };

  it("status, progress and flow.cost carry the total, staged runs included; with no cap, nothing stops", async () => {
    const s = copy();
    const id = neutral(s);
    expect((await flowNext({ ...s, exec: s.tools.exec }, id)).ran).toBe("check");
    // The step before the packet (S2-07) makes the flow's one model call; the spend below is what the run log holds after it.
    expect((await flowNext({ ...s, exec: s.tools.exec }, id)).ran).toBe("cross-platform");
    const before = flowStatus(s.root, id, NOW()).spentUsd;
    spend(s.root, id, 120);
    expect(flowStatus(s.root, id, NOW()).spentUsd).toBeCloseTo(before + 120, 6);
    const progress: any[] = [];
    await flowNext({ ...s, exec: s.tools.exec, onProgress: (p: any) => progress.push(p) } as any, id);
    expect(progress.length).toBeGreaterThan(0);
    expect(progress.every((p) => p.spentUsd >= 120)).toBe(true);
    expect(api.changeCost(s.root, id).costUsd).toBeGreaterThanOrEqual(120);
  }, LONG);

  it("a cap the project sets stops a step that was not checked before (the checks on the code)", async () => {
    const s = copy();
    writeFileSync(join(s.root, ".sherpa/config.yaml"), readFileSync(join(s.root, ".sherpa/config.yaml"), "utf8").replace("budgets: {run: 5, ir: 2, gate: 1.5}", "budgets: {run: 5, ir: 2, gate: 1.5, change: {soft: 0.5, hard: 1}}"));
    const id = neutral(s);
    spend(s.root, id, 0.75);
    await expect(flowNext({ ...s, exec: s.tools.exec }, id)).rejects.toThrow(/past its soft cap of \$0\.5/);
    expect(loadChange(s.root, id).status).toBe("behavior");
  }, LONG);
});
