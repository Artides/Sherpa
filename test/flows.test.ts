import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { loadChange } from "../src/core/backport/change.js";
import { PHASES, flowAnswer, flowConfirm, flowNext, flowStart, flowStatus } from "../src/core/flow/flow.js";
import { loadApprovals } from "../src/core/gates/approvals.js";
import { drive } from "./support/flow.js";
import { Workspace } from "../src/core/workspace.js";
import { fakeTools, writtenFrom } from "./support/code-side.js";
import { NOW, sampleCopy, standIn } from "./support/stand-in.js";
import { OWNER, STRANGER } from "./support/signers.js";

/**
 * The two flows (0170–0171): flow A the first time, from an interview to G4 on both targets, driven only by `flow.status`,
 * `flow.next` and the person's acts; two decisions (the brief and the Result) and one signature per Result.
 */

const implementer = (call: { label: string }) => (call.label.startsWith("implement:") ? writtenFrom(call as never) : call.label.startsWith("g3.skill:") ? { label: call.label, output: { holds: true, quote: "", reason: "" } } : undefined);

describe("flow A, the first time: a creation from an interview", () => {
  it("goes from what the developer asks for to G4 on both targets, with two decisions", async () => {
    const root = sampleCopy({ ir: false, real: true });
    const provider = standIn(root, implementer);
    const tools = fakeTools(root);
    const session: api.Session = { root, provider, now: NOW, exec: tools.exec };
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));

    // A creation names its brief and what the developer asks for; nothing else is needed, and no model is called.
    expect(() => flowStart(root, { mode: "create", brief: "notes" }, NOW())).toThrow(/asks for/);
    const started = flowStart(root, { mode: "create", brief: "notes", request: fixture.request! }, NOW());
    expect(started).toMatchObject({ mode: "create", entry: "interview", brief: "notes", status: "open" });
    expect(provider.calls.length).toBe(0);
    expect(flowStatus(root, started.id, NOW())).toMatchObject({ flow: "A", phase: "interview", next: "interview", waiting: null });

    // The interviewer asks; the status carries its question, and an answer is the person's act.
    await flowNext(session, started.id);
    const asked = flowStatus(root, started.id, NOW());
    expect(asked.waiting).toMatchObject({ who: "person", what: "answer", act: "flow.answer", questions: [{ id: "T-2", by: "interviewer", question: expect.any(String) }] });
    expect((await flowNext(session, started.id)).ran).toBeNull();

    const { phases, acts, last } = await drive(session, started.id, { answers: fixture.answers! });
    // The phases of flow A, in the order of the spine; freeze, generate and G3 run inside the green light, programs only.
    expect(phases).toEqual(["interview", "g1", "ir", "g2", "green-light", "g4", "done"]);
    expect(phases.every((p, i) => i === 0 || PHASES.indexOf(p as never) > PHASES.indexOf(phases[i - 1] as never))).toBe(true);
    // The person confirms the brief (an answer) and gives one green light (S2-01, 0183).
    expect(acts.filter((a) => a !== "answer")).toEqual(["confirm brief", "evaluator", "green-light"]);
    expect(last.change.status).toBe("done");
    const change = loadChange(root, started.id);
    expect(change.irs).toEqual(["notes.domain", "notes.note-store", "notes.feature", "notes.app"]);
    expect(change.confirmed?.brief).toMatchObject({ id: "notes", by: "sample-developer" });
    // Exactly one approval recorded by the flow: its green light, which names every IR it froze; G3's are program verdicts.
    expect(change.result!.approvals).toEqual([`GL-${started.id}-1`]);
    const lit = loadApprovals(root).filter((a) => a.artifact === started.id);
    expect(lit.map((a) => a.id)).toEqual([`GL-${started.id}-1`]);
    expect(lit[0]!.irs!.map((x) => x.ir)).toEqual(change.irs);
    expect(change.result!.verdicts!.length).toBe(8);
    const ws = Workspace.load(root);
    expect(change.irs!.every((x) => ws.file(x)!.data["status"] === "frozen")).toBe(true);
    expect(api.changeCount(root, started.id)).toMatchObject({ decisions: 1 });
    expect(api.changeCost(root, started.id).costUsd).toBeGreaterThanOrEqual(0);
    expect(existsSync(join(root, ".sherpa", "runs", `${started.id}.jsonl`))).toBe(true);
  }, 600_000);

  it("refuses a second creation, a creation on a frozen app, and a packet the person was not shown", async () => {
    const root = sampleCopy({ ir: false, real: true });
    const provider = standIn(root);
    const session: api.Session = { root, provider, now: NOW };
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));
    const started = flowStart(root, { mode: "create", brief: "notes", request: fixture.request! }, NOW());
    expect(() => flowStart(root, { mode: "create", brief: "other", request: "x" }, NOW())).toThrow(/open already/);
    await flowNext(session, started.id);
    for (const answer of fixture.answers!) {
      flowAnswer(root, started.id, answer, undefined, NOW());
      await flowNext(session, started.id);
    }
    await flowNext(session, started.id); // G1's packet
    const g1 = flowStatus(root, started.id, NOW());
    expect(g1).toMatchObject({ phase: "g1", waiting: { who: "person", what: "confirm", confirm: "brief", packet: expect.stringMatching(/^sha256:/) } });
    await expect(flowConfirm(session, started.id, "sha256:other", { key: OWNER })).rejects.toThrow(/not what waits/);
    await expect(flowConfirm(session, started.id, g1.waiting!.packet!, { key: STRANGER })).rejects.toThrow();
    expect(flowStatus(root, started.id, NOW()).phase).toBe("g1");
    // The brief changes between its packet and the signature (S1-07): the packet is stale, dropped, and staged again.
    const open = ((parse(readFileSync(join(root, ".sherpa/briefs/notes.brief.yaml"), "utf8")) as { openQuestions?: { id: string }[] }).openQuestions ?? []).map((q) => q.id);
    expect(open.length).toBeGreaterThan(0);
    api.questionClose(root, "notes", open[0]!, { key: OWNER });
    const stale = await flowConfirm(session, started.id, g1.waiting!.packet!, { key: OWNER }).then(() => undefined, (e: Error & { rule?: string }) => e);
    expect(stale?.rule).toBe("packet/stale");
    expect(flowStatus(root, started.id, NOW())).toMatchObject({ phase: "g1", waiting: null, next: "g1" });
    await flowNext(session, started.id);
    const again = flowStatus(root, started.id, NOW()).waiting!.packet!;
    expect(again).not.toBe(g1.waiting!.packet);
    await flowConfirm(session, started.id, again, { key: OWNER });
    expect(loadChange(root, started.id).confirmed?.brief).toMatchObject({ id: "notes", packet: again });
  }, 300_000);
});
