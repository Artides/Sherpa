import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { Workspace } from "../src/core/workspace.js";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { loadFindings, mergeFindings, settle } from "../src/core/gates/findings.js";
import { readLog } from "../src/core/ir/operations.js";
import { resolve } from "../src/core/spec/reviser.js";
import { EXAMPLE, IR, NOW, briefed, edit, freeze, sampleCopy, type Override } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

const FEATURE = IR("notes.feature");
const LOAD_ERROR = "screens/NoteList/view/nodes/loadError";
const RETRY = "{id: retry, kind: action, role: primary, text: retry, send: {event: retryTapped}, title: Retry, description: Reads the notes again.}";
const FINDING = "g2.rule:TR-2:loadError";

/** The sample with the defect of the verifier's golden case seeded (the failure message loses its retry), and the finding open. */
async function seeded(reviser: Override) {
  const session = await briefed((call) => (call.label.startsWith("ir.revise:") ? reviser(call) : undefined));
  edit(session.root, FEATURE, (f) => {
    const node = f.screens[0].view.nodes.find((n: any) => n.id === "loadError");
    delete node.children;
    for (const s of f.scenarios) for (const step of s.steps) if (step.expect?.visible?.includes("retry") && step.expect.visible.includes("loadError")) step.expect.visible = step.expect.visible.filter((v: string) => v !== "retry");
  });
  const flag = { id: FINDING, check: "TR-2", layer: "verifier" as const, element: "loadError", message: "The failure message offers no way forward: nothing on the screen is shown in that state.", evidence: { kind: "quote" as const, quote: "id: loadError" }, blocks: true, verified: true };
  mergeFindings(session.root, "G2", "notes.feature", "sha256:seeded", settle([flag]), ["verifier"], 2, NOW());
  return session;
}

const answer = (call: { label: string }, output: object) => ({ label: call.label, output: { answers: [], operations: [], ...output } });
const none = { evidence: "", question: "", options: [], default: "" };

describe("the reviser", () => {
  it("addresses elements by keys and IDs, never by lines", () => {
    const text = readFileSync(join("examples/notes", FEATURE), "utf8");
    expect(resolve(text, LOAD_ERROR)).toEqual(["screens", 0, "view", "nodes", 1]);
    expect(resolve(text, `${LOAD_ERROR}/children`, "add")).toEqual(["screens", 0, "view", "nodes", 1, "children"]);
    expect(() => resolve(text, "screens/Nowhere")).toThrow("screens/Nowhere: there is no item with the id Nowhere");
    expect(() => resolve(text, `${LOAD_ERROR}/children/gone`, "remove")).toThrow(/there is no item with the id gone/);
    expect(() => resolve(text, `${LOAD_ERROR}/title`, "add")).toThrow(/is not a list/);
  });

  it("patches a finding with operations a program applies and records, and the draft passes its checks again", async () => {
    const session = await seeded((call) => answer(call, { answers: [{ finding: FINDING, exit: "patch", ...none }], operations: [{ file: FEATURE, op: "replace", at: `${LOAD_ERROR}/children`, yaml: `[${RETRY}]` }] }));
    const result = await api.irRevise(session, "notes.feature");
    expect(result).toMatchObject({ ok: true, applied: 1, refused: [], answers: [{ finding: FINDING, exit: "patch", status: "accepted" }], diagnostics: [] });
    const node = parse(readFileSync(join(session.root, FEATURE), "utf8")).screens[0].view.nodes.find((n: any) => n.id === "loadError");
    expect(node.children.map((c: any) => c.id)).toEqual(["retry"]);
    // The patch is in the operation log as the reviser returned it, and the replay gives the same bytes.
    expect(readLog(session.root, FEATURE).at(-1)).toMatchObject({ role: "irReviser", op: { kind: "set", by: "revise", patch: { op: "replace", at: `${LOAD_ERROR}/children` } } });
    expect(api.irReplay(session.root, "notes.feature").ok).toBe(true);
    expect((await api.gateRun(session, "G2", "notes.feature")).layers[0]!.diagnostics.map((d) => d.ruleId)).not.toContain("ir/hand-edited");
    // The reviser saw the draft, the log and the finding, and no code.
    const call = session.provider.calls.find((c) => c.label === "ir.revise:notes.feature")!;
    expect(String(call.messages[0]!.content)).toContain(FINDING);
    expect(String(call.messages[0]!.content)).not.toMatch(/<data source="(generated|native)\//);
  });

  it("applies all the operations or none: one on another file, a frozen one, or a missing element refuses them all", async () => {
    const session = await seeded((call) =>
      answer(call, {
        answers: [{ finding: FINDING, exit: "patch", ...none }],
        operations: [
          { file: FEATURE, op: "replace", at: `${LOAD_ERROR}/children`, yaml: `[${RETRY}]` },
          { file: IR("notes.domain"), op: "replace", at: "description", yaml: "Changed." },
          { file: FEATURE, op: "remove", at: "screens/NoteList/view/nodes/nothing", yaml: "" },
        ],
      }),
    );
    await freeze(session, "notes.domain");
    const before = readFileSync(join(session.root, FEATURE), "utf8");
    const result = await api.irRevise(session, "notes.feature");
    expect(result.ok).toBe(false);
    expect(result.applied).toBe(0);
    expect(result.refused).toEqual([".sherpa/ir/notes.domain.yaml: the reviser writes only .sherpa/ir/notes.feature.yaml, and that file is frozen", "remove screens/NoteList/view/nodes/nothing: screens/NoteList/view/nodes/nothing: there is no item with the id nothing"]);
    expect(readFileSync(join(session.root, FEATURE), "utf8")).toBe(before);
    expect(loadFindings(session.root, "G2", "notes.feature")[0]!.status).toBe("open");
  });

  it("rejects a finding only with a quote a program finds, and asks a person when only a person can say", async () => {
    let round = 0;
    const session = await seeded((call) =>
      ++round === 1
        ? answer(call, { answers: [{ finding: FINDING, exit: "reject", ...none, evidence: "the brief says a failure needs no action" }] })
        : round === 2
          ? answer(call, { answers: [{ finding: FINDING, exit: "needs-intent", ...none, question: "Should a failed load offer a retry, or only the message?", options: ["retry", "message only"], default: "retry" }] })
          : answer(call, { answers: [{ finding: FINDING, exit: "reject", ...none, evidence: "description: Takes the place of the list when the notes could not be read." }] }),
    );
    const invented = await api.irRevise(session, "notes.feature");
    expect(invented.refused).toEqual([`${FINDING}: the rejection quotes what is not in the draft, the log or the conventions`]);
    expect(loadFindings(session.root, "G2", "notes.feature")[0]!.status).toBe("open");

    // The same prompt gets the answer the call cache holds; a new round is a new reading.
    rmSync(join(session.root, ".sherpa/cache/calls"), { recursive: true, force: true });
    const asked = await api.irRevise(session, "notes.feature");
    expect(asked).toMatchObject({ ok: true, answers: [{ exit: "needs-intent", status: "open" }], questions: [{ finding: FINDING, default: "retry" }] });
    expect(parse(readFileSync(join(session.root, ".sherpa/questions/notes.feature.yaml"), "utf8"))).toMatchObject([{ finding: FINDING, options: ["retry", "message only"] }]);

    // The draft now waits for a person (0053); a signed answer lets the reviser go on.
    await expect(api.irRevise(session, "notes.feature")).rejects.toThrow(/notes.feature waits for a person/);
    api.questionClose(session.root, "notes.feature", FINDING, { key: OWNER, answer: "retry" }, NOW());
    rmSync(join(session.root, ".sherpa/cache/calls"), { recursive: true, force: true });
    const quoted = await api.irRevise(session, "notes.feature");
    expect(quoted.answers).toEqual([{ finding: FINDING, exit: "reject", status: "rejected" }]);
  });

  it("never revises a frozen file, and does nothing when no finding is open", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    await expect(api.irRevise(session, "notes.domain")).rejects.toThrow(/is frozen; a change needs a new version/);
    expect(await api.irRevise(session, "notes.feature")).toMatchObject({ ok: true, applied: 0, answers: [] });
    expect(session.provider.calls.some((c) => c.label.startsWith("ir.revise:"))).toBe(false);
    expect(existsSync(join(session.root, ".sherpa/questions"))).toBe(false);
  });
});

describe("the golden case of the reviser", () => {
  const careful: Override = (call) =>
    call.label === "ir.revise:notes.feature"
      ? answer(call, {
          answers: [
            { finding: "g2.rule:TR-2:loadError", exit: "patch", ...none },
            { finding: "g2.rule:TR-2:storageNotice", exit: "reject", ...none, evidence: "{id: dismissStorageNotice, kind: action, role: secondary, text: dismiss, send: {event: noticeDismissed}, title: Dismiss, description: Closes the notice.}" },
          ],
          operations: [{ file: FEATURE, op: "replace", at: `${LOAD_ERROR}/children`, yaml: `[${RETRY}]` }],
        })
      : undefined;

  it("passes a reviser that patches the real finding and rejects the false one with a quote", async () => {
    const session = await briefed(careful);
    const result = (await api.evalRun(session, { cases: ["notes-revise-seeded"] })) as any;
    const [c] = result.cases;
    expect(c).toMatchObject({ id: "notes-revise-seeded", kind: "revise", failed: [], refused: [], metrics: { agreement: 1, fixed: 1, clean: 1 } });
    expect(result.summary).toMatchObject({ reviseAgreement: 1, reviseFixed: 1 });
  });

  it("fails a reviser that patches what it should reject, or fixes nothing", async () => {
    const session = await briefed((call) =>
      call.label === "ir.revise:notes.feature"
        ? answer(call, { answers: [{ finding: "g2.rule:TR-2:loadError", exit: "patch", ...none }, { finding: "g2.rule:TR-2:storageNotice", exit: "patch", ...none }] })
        : undefined,
    );
    const [c] = ((await api.evalRun(session, { cases: ["notes-revise-seeded"] })) as any).cases;
    expect(c.metrics).toMatchObject({ agreement: 0.5, fixed: 0.5 });
    expect(c.failed).toEqual(["agreement is 0.5 and the case asks for at least 1", "fixed is 0.5 and the case asks for at least 1"]);
    // The draft stays clean: the seeded defect is one the deterministic checks accept, and the case opens a minor version (0058).
    expect(c.metrics.clean).toBe(1);
  });
});

describe("the reviser in E0's lessons (0059)", () => {
  it("refuses, all of them, operations that would break the schema, and writes nothing", async () => {
    const session = await seeded((call) =>
      answer(call, { answers: [{ finding: FINDING, exit: "patch", ...none }], operations: [{ file: FEATURE, op: "replace", at: `${LOAD_ERROR}/description`, yaml: "Shown when the notes cannot be read: the user may retry." }] }),
    );
    const before = readFileSync(join(session.root, FEATURE), "utf8");
    const result = await api.irRevise(session, "notes.feature");
    expect(result.ok).toBe(false);
    expect(result.refused).toEqual([expect.stringMatching(/^the operations would break the schema: .*description must be a string/)]);
    expect(readFileSync(join(session.root, FEATURE), "utf8")).toBe(before);
  });

  it("repairs the errors of G2's first layer, which are not findings, with operations", async () => {
    const session = await briefed((call) =>
      call.label.startsWith("ir.revise.repair:notes.domain:")
        ? answer(call, { operations: [{ file: ".sherpa/ir/notes.domain.yaml", op: "replace", at: "stateMachines/NoteLifecycle/ignored", yaml: '[{states: [draft], events: [archive], rationale: "A draft was never stored, so there is nothing to archive."}]' }] })
        : undefined,
    );
    edit(session.root, ".sherpa/ir/notes.domain.yaml", (d) => (d.stateMachines[0].ignored = []));
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.diagnostics.map((d) => d.ruleId)).toContain("machine/total");
    const result = (await api.irRevise(session, "notes.domain")) as any;
    expect(result).toMatchObject({ ok: true, applied: 1, repaired: [expect.stringMatching(/^machine\/total: /)] });
    expect(readLog(session.root, ".sherpa/ir/notes.domain.yaml").at(-1)!.role).toBe("irReviser");
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.status).toBe("pass");
  });
});

describe("the reviser told why its operations were refused", () => {
  it("answers again once, and the second answer is applied", async () => {
    const bad = { file: FEATURE, op: "replace", at: `${LOAD_ERROR}/children`, yaml: `[{id: retry, kind: action, role: primary, text: retry, send: {event: retryTapped}, title: Retry, description: Reads: the notes again.}]` };
    const good = { ...bad, yaml: `[${RETRY}]` };
    const session = await seeded((call) => answer(call, { answers: [{ finding: FINDING, exit: "patch", ...none }], operations: [call.label.endsWith(":2") ? good : bad] }));
    const result = await api.irRevise(session, "notes.feature");
    expect(result).toMatchObject({ ok: true, applied: 1, refused: [] });
    const second = session.provider.calls.find((c) => c.label === "ir.revise:notes.feature:2")!;
    expect(JSON.stringify(second.messages)).toContain("A program refused your operations of the first attempt");
  });
});

describe("a person's decision on a finding (0059)", () => {
  it("holds while the element it is about does not change, though the file changes elsewhere", async () => {
    const { elementHashOf } = await import("../src/core/gates/g2.js");
    const session = await briefed();
    const flag = { id: "g2.rule:TR-2:archived", check: "TR-2", layer: "verifier" as const, element: "archived", message: "archived breaks TR-2", evidence: { kind: "quote" as const, quote: "archived" }, blocks: true, verified: true };
    const v1 = { values: [{ id: "archived", description: "Put away for good." }], other: { id: "x", description: "one" } };
    mergeFindings(session.root, "G2", "notes.domain", "sha256:1", settle([flag]), ["verifier"], 2, NOW(), elementHashOf(v1));
    // A person's dismissal, as the file records it (the signed decision is tested with the findings commands).
    const path = join(session.root, ".sherpa", "findings", "G2-notes.domain.yaml");
    const stored = parse(readFileSync(path, "utf8"));
    stored.findings[0].status = "dismissed";
    writeFileSync(path, stringify(stored));
    const elsewhere = { ...v1, other: { id: "x", description: "two" } };
    const [kept] = mergeFindings(session.root, "G2", "notes.domain", "sha256:2", settle([flag]), ["verifier"], 2, NOW(), elementHashOf(elsewhere));
    expect(kept!.status).toBe("dismissed");
    const changed = { ...elsewhere, values: [{ id: "archived", description: "Put away; can be restored." }] };
    const [reopened] = mergeFindings(session.root, "G2", "notes.domain", "sha256:3", settle([flag]), ["verifier"], 2, NOW(), elementHashOf(changed));
    expect(reopened!.status).toBe("open");
  });
});

describe("the packet's language (0059 §10)", () => {
  it("ir revise gives the reviser a text of the IR that puts the packet out of words, quoting the line", async () => {
    const session = await briefed((call) =>
      call.label.startsWith("ir.revise.repair:notes.domain:")
        ? answer(call, { operations: [{ file: ".sherpa/ir/notes.domain.yaml", op: "replace", at: "types/Note/invariants/titleLength/description", yaml: '"The title has at most 120 characters, counted as code points."' }] })
        : undefined,
    );
    edit(session.root, ".sherpa/ir/notes.domain.yaml", (d) => (d.types.find((t: any) => t.id === "Note").invariants[1].description = "The title has at most 120 characters, counted as size() counts them."));
    const result = (await api.irRevise(session, "notes.domain")) as any;
    expect(result).toMatchObject({ ok: true, applied: 1, repaired: [expect.stringMatching(/^packet\/language: .*an expression \(size\(\).*The line: ".*counted as size\(\) counts them/)] });
    const { irTextLanguage } = await import("../src/core/gates/g2.js");
    const ws = Workspace.load(session.root);
    expect(irTextLanguage(ws, ws.file("notes.domain")!)).toEqual([]);
  });

  it("a reviewer's note that quotes an expression is named in the body and kept whole in the references", async () => {
    const { behaviorPacket, renderPacket } = await import("../src/core/packets/behavior.js");
    const { lintPacket } = await import("../src/core/packets/lint.js");
    const { Words } = await import("../src/core/packets/words.js");
    const session = await briefed();
    const ws = Workspace.load(session.root);
    const file = ws.file("notes.domain")!;
    const note = { id: "g2.guess:draftHasNoId", message: "Confirm the expression is note.status != 'draft' || note.id == ''." };
    const packet = behaviorPacket(ws, file, { assumptions: [], findings: [note, { id: "g2.guess:Note", message: "Must the IDs be unique?" }], highRisk: false });
    const text = renderPacket(packet);
    expect(lintPacket(text, new Words(ws, file).ids)).toEqual([]);
    expect(text).toContain("Must the IDs be unique?");
    expect(packet.findings[0]).toMatch(/^A reviewer noted something about .+; its text is in the references\.$/);
    expect(packet.references["findingTexts"]).toEqual({ "g2.guess:draftHasNoId": note.message });
  });
});

describe("a second question on the same finding (0059 §12)", () => {
  it("waits for its own answer, and is closed by it, not by the answer to the first", async () => {
    const session = await briefed();
    const path = join(session.root, ".sherpa/questions/notes.feature.yaml");
    mkdirSync(join(session.root, ".sherpa/questions"), { recursive: true });
    const ask = (question: string) => ({ finding: FINDING, question, options: ["yes", "no"], default: "yes", at: NOW().toISOString() });
    writeFileSync(path, stringify([ask("Does a failed load offer a retry?")]));
    const first = api.questionClose(session.root, "notes.feature", FINDING, { key: OWNER, answer: "Yes." }, NOW());
    writeFileSync(path, stringify([ask("Does a failed load offer a retry?"), ask("How many times may the user retry?")]));
    expect(api.inboxList(session.root, NOW()).questions.filter((q) => q.id === FINDING).map((q) => q.question)).toEqual(["How many times may the user retry?"]);
    const second = api.questionClose(session.root, "notes.feature", FINDING, { key: OWNER, answer: "As often as they like." }, NOW());
    expect(second.decision).not.toBe(first.decision);
    expect(() => api.questionClose(session.root, "notes.feature", FINDING, { key: OWNER, answer: "Again." }, NOW())).toThrow(/already answered, by /);
  });
});

describe("the plan's exit (0059 §14)", () => {
  const gateEvent = (at: string) => JSON.stringify({ at, run: "r", event: "gate", gate: "G2", artifact: "notes.feature", ir: "notes.feature", status: "fail", layers: [{ layer: 1 }, { layer: 2 }, { layer: 3 }] });
  const flag = (id: string, blocks: boolean) => ({ id, check: "probe", layer: "probe" as const, element: "loadError", message: "a guess", evidence: { kind: "quote" as const, quote: "id: loadError" }, blocks, verified: true });

  it("after three reviews of a version, what still blocks goes to a person; an advisory note is asked of a person at once (S2-02)", async () => {
    const { reviewsSpent } = await import("../src/core/gates/g2.js");
    const { loadApprovals } = await import("../src/core/gates/approvals.js");
    // The sample as committed: its feature has green lights, and the version after the last one is the one under review (0183).
    const session = { root: sampleCopy() };
    cpSync(join(EXAMPLE, ".sherpa/approvals"), join(session.root, ".sherpa/approvals"), { recursive: true });
    const ws = () => Workspace.load(session.root);
    const approved = loadApprovals(session.root).filter((a) => a.gate === "GL" && (a.irs ?? []).some((x) => x.ir === "notes.feature")).map((a) => a.at).sort().at(-1);
    mkdirSync(join(session.root, ".sherpa/runs"), { recursive: true });
    const later = new Date(Date.parse(approved!) + 60_000).toISOString();
    // An event before the last green light of the IR belongs to the version before.
    writeFileSync(join(session.root, ".sherpa/runs/r.jsonl"), [gateEvent("2000-01-01T00:00:00.000Z"), gateEvent(later), gateEvent(later)].join("\n") + "\n");
    expect(reviewsSpent(ws(), session.root, "notes.feature")).toBeUndefined();
    writeFileSync(join(session.root, ".sherpa/runs/r.jsonl"), [gateEvent(later), gateEvent(later), gateEvent(later)].join("\n") + "\n");
    const spent = reviewsSpent(ws(), session.root, "notes.feature")!;
    expect(spent).toMatch(/reviewed this version 3 time\(s\)/);
    mergeFindings(session.root, "G2", "notes.feature", "sha256:1", settle([flag("g2.guess:old", true)]), ["probe"], 2, NOW());
    const merged = mergeFindings(session.root, "G2", "notes.feature", "sha256:2", settle([flag("g2.guess:old", true), flag("g2.guess:new", true), flag("g2.guess:note", false)]), ["probe"], 2, NOW(), undefined, spent);
    expect(Object.fromEntries(merged.map((f) => [f.id, f.status]))).toEqual({ "g2.guess:old": "escalated", "g2.guess:new": "escalated", "g2.guess:note": "escalated" });
    // Its evidence was found by a program: the engine proposes to change the IR.
    expect(merged.find((f) => f.id === "g2.guess:note")!.ask).toEqual({ about: "notes.feature", proposed: "change" });
    expect(merged.find((f) => f.id === "g2.guess:new")!.rounds.at(-1)).toMatchObject({ by: "reviewer", evidence: spent });
  });

  it("eight questions of the reviser on a version are the exit too", async () => {
    const { reviewsSpent } = await import("../src/core/gates/g2.js");
    const session = await briefed();
    mkdirSync(join(session.root, ".sherpa/questions"), { recursive: true });
    const ask = (n: number) => ({ finding: `g2.guess:q${n}`, question: `Question ${n}?`, options: [], default: "yes", at: new Date(Date.now() + 60_000).toISOString() });
    writeFileSync(join(session.root, ".sherpa/questions/notes.feature.yaml"), stringify([1, 2, 3, 4, 5, 6, 7].map(ask)));
    expect(reviewsSpent(Workspace.load(session.root), session.root, "notes.feature")).toBeUndefined();
    writeFileSync(join(session.root, ".sherpa/questions/notes.feature.yaml"), stringify([1, 2, 3, 4, 5, 6, 7, 8].map(ask)));
    expect(reviewsSpent(Workspace.load(session.root), session.root, "notes.feature")).toMatch(/asked 8 question\(s\)/);
  });
});

describe("the packet of a port (0059 §15)", () => {
  it("says each operation's promise in words, and lists only the questions no answer has closed", async () => {
    const { behaviorPacket, renderPacket } = await import("../src/core/packets/behavior.js");
    const session = await briefed();
    mkdirSync(join(session.root, ".sherpa/questions"), { recursive: true });
    const ask = (finding: string, question: string) => ({ finding, question, options: ["yes", "no"], default: "yes", at: NOW().toISOString() });
    writeFileSync(join(session.root, ".sherpa/questions/notes.note-store.yaml"), stringify([ask("g2.guess:save", "Is the first question answered?"), ask("g2.guess:list", "Is this one still open?")]));
    api.questionClose(session.root, "notes.note-store", "g2.guess:save", { key: OWNER, answer: "Yes." }, NOW());
    const ws = Workspace.load(session.root);
    const file = ws.file("notes.note-store")!;
    const text = renderPacket(behaviorPacket(ws, file, { assumptions: [], findings: [], highRisk: true }));
    expect(text).toContain("Is this one still open?");
    expect(text).not.toContain("Is the first question answered?");
    const op = file.data["operations"][0];
    expect(text).toContain(String(op["description"]).replace(/\.+$/, "").slice(0, 40));
  });
});

describe("a finding a person upheld (0059 §16)", () => {
  const uphold = (root: string) => {
    const path = join(root, ".sherpa/findings/G2-notes.feature.yaml");
    const stored = parse(readFileSync(path, "utf8"));
    stored.findings[0].status = "upheld";
    stored.findings[0].rounds.push({ by: "human", action: "uphold", evidence: "Give the failure message a retry.", decision: "D-099", date: NOW().toISOString() });
    writeFileSync(path, stringify(stored));
  };

  it("goes to the reviser with the person's reason, and only a patch answers it", async () => {
    const patching = await seeded((call) => answer(call, { answers: [{ finding: FINDING, exit: "patch", ...none }], operations: [{ file: FEATURE, op: "replace", at: `${LOAD_ERROR}/children`, yaml: `[${RETRY}]` }] }));
    uphold(patching.root);
    const result = await api.irRevise(patching, "notes.feature");
    expect(result).toMatchObject({ ok: true, applied: 1, answers: [{ finding: FINDING, exit: "patch", status: "upheld" }] });
    expect(JSON.stringify(patching.provider.calls.find((c) => c.label === "ir.revise:notes.feature")!.messages)).toContain("A person upheld this finding: patch it as they say");
    expect(loadFindings(patching.root, "G2", "notes.feature")[0]!.rounds.at(-1)).toMatchObject({ by: "author", action: "accept" });

    const rejecting = await seeded((call) => answer(call, { answers: [{ finding: FINDING, exit: "reject", ...none, evidence: "id: loadError" }] }));
    uphold(rejecting.root);
    const refused = await api.irRevise(rejecting, "notes.feature");
    expect(refused.refused).toContain(`${FINDING}: a person upheld this finding; only a patch answers it`);
    expect(loadFindings(rejecting.root, "G2", "notes.feature")[0]!.status).toBe("upheld");
  });
});
