import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { lintPacket } from "../src/core/packets/lint.js";
import { Words } from "../src/core/packets/words.js";
import { loadApprovals } from "../src/core/gates/approvals.js";
import { loadFindings, settle } from "../src/core/gates/findings.js";
import { mutantsOf, mutationReport } from "../src/core/interpreter/mutate.js";
import { loadLog } from "../src/core/spec/decisions.js";
import { Workspace } from "../src/core/workspace.js";
import { IR, NOW, briefed, dataOf, edit, freeze, sampleCopy, standIn, type Override } from "./support/stand-in.js";
import { OWNER, approveAs, freezeAs } from "./support/signers.js";

const BRIEF = ".sherpa/briefs/notes.brief.yaml";
const layer = (result: { layers: { name: string; status: string }[] }) => `${result.layers.at(-1)!.name}: ${result.layers.at(-1)!.status}`;
const ids = (result: { layers: { findings: { id: string }[] }[] }) => result.layers.flatMap((l) => l.findings.map((f) => f.id));

async function interviewed(override?: Override) {
  const root = sampleCopy();
  const session = { root, provider: standIn(root, override), runId: "test", now: NOW };
  await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
  return session;
}

describe("G1, the gate of the brief", () => {
  it("layer 1 fails a brief whose template is incomplete", async () => {
    const session = await interviewed();
    edit(session.root, BRIEF, (b) => {
      delete b.guardrails[0].criterion;
      b.outOfScope = [];
      delete b.openQuestions[0].owner;
      delete b.openQuestions[0].default;
    });
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("fail");
    expect(layer(result)).toBe("deterministic: fail");
    const where = result.layers[0]!.diagnostics.map((d) => d.message).join("\n");
    expect(where).toMatch(/criterion/);
    expect(where).toMatch(/owner/);
    expect(where).toMatch(/default/);
    expect(where).toMatch(/outOfScope/);
  });

  it("layer 1 fails a statement that names a turn the interview does not have, and a transcript that changed", async () => {
    const session = await interviewed();
    edit(session.root, BRIEF, (b) => (b.expectedResult[0].turns = [99]));
    expect((await api.gateRun(session, "G1", "notes")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["brief/turn"]);
    const again = await interviewed();
    edit(again.root, ".sherpa/briefs/notes.interview.yaml", (t) => (t.turns[2].text = "They can also delete notes."));
    expect((await api.gateRun(again, "G1", "notes")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["brief/interview-hash"]);
  });

  it("layer 1 fails while a question that closes at G1 is open; a high-risk question never takes its default", async () => {
    const session = await interviewed();
    edit(session.root, BRIEF, (b) => Object.assign(b.openQuestions[0], { closesAt: "G1", highRisk: true }));
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("fail");
    expect(result.layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["question/overdue"]);
    expect(() => api.questionClose(session.root, "notes", "Q-1", { key: OWNER }, NOW())).toThrow(/high risk/);
    const closed = api.questionClose(session.root, "notes", "Q-1", { key: OWNER, answer: "No." }, NOW());
    expect(loadLog(session.root, "notes")!.entries.at(-1)).toMatchObject({ id: closed.decision, closes: "Q-1", source: "gate", by: "sample-developer", signer: expect.stringMatching(/^SHA256:/) });
    expect((await api.gateRun(session, "G1", "notes")).layers[0]!.status).toBe("pass");
  });

  const contradiction = (quoteA: string): Override => (call) =>
    call.label.startsWith("g1.contradictions") ? { label: call.label, output: { contradictions: [{ a: "R-4", b: "X-1", quoteA, quoteB: "Deleting a note", reason: "Leaving the list for good is deletion." }] } } : undefined;

  it("layer 2 fails on a contradiction whose quotes are in the statements, and lists it", async () => {
    const session = await interviewed(contradiction("leaves the list for good"));
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("fail");
    expect(layer(result)).toBe("verifier: fail");
    expect(result.layers[1]!.findings[0]).toMatchObject({ id: "g1.contradiction:R-4~X-1", severity: "blocking", status: "open", evidence: { kind: "quote", verified: true } });
    expect(api.findingList(session.root, "G1", "notes").findings.length).toBe(1);
  });

  it("a contradiction whose quote is not in the statement does not block: it goes to the developer", async () => {
    const session = await interviewed(contradiction("is deleted for good"));
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("needs-human");
    expect((result.packet!["findings"] as any[])[0]).toMatchObject({ id: "g1.contradiction:R-4~X-1", severity: "advisory" });
  });

  it("a contradiction deferred by a question with owner, stage and default does not block", async () => {
    const session = await interviewed(contradiction("leaves the list for good"));
    edit(session.root, BRIEF, (b) => (b.openQuestions[0].about = ["R-4", "X-1"]));
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("needs-human");
    expect((result.packet!["findings"] as any[])[0].message).toMatch(/Deferred by Q-1, owned by the product owner, to close by G4/);
  });

  it("a statement the verifier cannot trace to its turns is shown to the developer", async () => {
    const session = await interviewed((call) => (call.label === "g1.trace:notes:R-2" ? { label: call.label, output: { supported: true, quote: "the user adds as many notes as they like", reason: "" } } : undefined));
    const result = await api.gateRun(session, "G1", "notes");
    expect(result.status).toBe("needs-human");
    expect((result.packet!["findings"] as any[]).map((f) => f.id)).toEqual(["g1.untraced:R-2"]);
  });

  it("the verifier gets one statement and its turns per call, as quoted data", async () => {
    const session = await interviewed();
    await api.gateRun(session, "G1", "notes");
    const call = session.provider.calls.find((c) => c.label === "g1.trace:notes:G-1")!;
    expect(dataOf(call).map((d) => d.source)).toEqual(["brief notes#G-1", "interview notes"]);
    expect(dataOf(call)[1]!.text).toBe("[5] developer: A note has a title and a body. The title is required. It has at least one character that is not white space and at most 120 characters. The body may be empty and has at most 10,000 characters.");
    expect(call.model).toBe("claude-haiku-5-5");
  });

  it("layer 3 waits for the person's confirmation in a flow; it is bound to the brief's hash and a change voids it (0183)", async () => {
    const session = await interviewed();
    expect(layer(await api.gateRun(session, "G1", "notes"))).toBe("confirmation: needs-human");
    const { approval } = await approveAs(session, "G1", "notes");
    expect(approval).toMatchObject({ gate: "GL", brief: { id: "notes" }, by: "sample-developer" });
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("pass");
    edit(session.root, BRIEF, (b) => (b.guardrails[0].criterion.value = 200));
    const after = await api.gateRun(session, "G1", "notes");
    expect(after.status).not.toBe("pass");
    expect(after.approval).toBeUndefined();
  });

  it("a brief is not confirmed before G1's programs reach its packet", async () => {
    const session = await interviewed();
    edit(session.root, BRIEF, (b) => (b.outOfScope = []));
    const { result, approval } = await approveAs(session, "G1", "notes");
    expect(result.status).toBe("fail");
    expect(approval).toBeUndefined();
    expect(loadApprovals(session.root)).toEqual([]);
  });
});

/**
 * The person keeps the IR as it is on every finding G2 asked about (S2-02), saying what answers it; returns what was asked, as
 * `[id, proposed]`.
 */
function keepAsked(root: string, ir: string): [string, string][] {
  const asked = loadFindings(root, "G2", ir).filter((f) => f.ask && f.status === "escalated");
  for (const f of asked) api.findingDecide(root, "G2", ir, f.id, "dismiss", "answered by the test: the IR says what it means", OWNER, NOW());
  return asked.map((f) => [f.id, f.ask!.proposed]);
}

describe("review findings", () => {
  it("a finding without evidence is discarded", () => {
    const flag = { check: "c", layer: "verifier" as const, element: "e", message: "m", blocks: true, verified: true };
    const out = settle([
      { ...flag, id: "a" },
      { ...flag, id: "b", evidence: { kind: "quote", quote: "  " } },
      { ...flag, id: "c", evidence: { kind: "quote", quote: "words" } },
      { ...flag, id: "d", evidence: { kind: "quote", quote: "words" }, verified: false },
    ]);
    expect(out.discarded).toBe(2);
    expect(out.kept.map((f) => [f.id, f.severity])).toEqual([["c", "blocking"], ["d", "advisory"]]);
  });

  it("author and reviewer get two rounds, then a person decides and the decision is logged", async () => {
    const violation: Override = (call) =>
      call.label === "g2.rule:notes.domain:TR-2" ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "NoteLifecycle", quote: "Archived is final", reason: "No way forward." }] } } : undefined;
    const session = await briefed(violation);
    edit(session.root, IR("notes.domain"), (d) => (d.stateMachines[0].description = "The life of a note. Archived is final."));
    const id = "g2.rule:TR-2:NoteLifecycle";
    const run = () => api.gateRun(session, "G2", "notes.domain");
    expect((await run()).status).toBe("fail");
    expect(() => api.findingAnswer(session.root, "G2", "notes.domain", id, "reject", "", NOW())).toThrow(/only with evidence/);
    expect(() => api.findingDecide(session.root, "G2", "notes.domain", id, "dismiss", "No.", OWNER, NOW())).toThrow(/only after the rounds/);
    api.findingAnswer(session.root, "G2", "notes.domain", id, "reject", "TR-2 is about failures; archiving is not a failure.", NOW());
    expect((await run()).status).toBe("fail");
    api.findingAnswer(session.root, "G2", "notes.domain", id, "reject", "D-003 decides that archived is final.", NOW());
    const escalated = await run();
    expect(escalated.status).toBe("needs-human");
    expect(escalated.layers.at(-1)!.findings[0]).toMatchObject({ id, status: "escalated" });
    const decided = api.findingDecide(session.root, "G2", "notes.domain", id, "dismiss", "Archiving is not a failure.", OWNER, NOW());
    expect(decided.status).toBe("dismissed");
    const entry = loadLog(session.root, "notes")!.entries.at(-1)!;
    expect(entry).toMatchObject({ source: "gate", closes: id, by: "sample-developer", signature: expect.stringContaining("BEGIN SSH SIGNATURE") });
    expect(decided.rounds.at(-1)).toMatchObject({ by: "human", action: "dismiss", decision: entry["id"] });
    expect(decided.rounds.map((r) => r.action)).toEqual(["flag", "reject", "flag", "reject", "flag", "dismiss"]);
    expect((await run()).layers.map((l) => l.status)).toEqual(["pass", "pass", "pass", "pass", "needs-human"]);
  });

  it("an accepted finding keeps the gate closed until the artifact no longer has it", async () => {
    let fixed = false;
    const session = await briefed((call) =>
      !fixed && call.label === "g2.rule:notes.domain:TR-2" ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "NoteLifecycle", quote: "The life of a note", reason: "r" }] } } : undefined,
    );
    expect((await api.gateRun(session, "G2", "notes.domain")).status).toBe("fail");
    api.findingAnswer(session.root, "G2", "notes.domain", "g2.rule:TR-2:NoteLifecycle", "accept", undefined, NOW());
    expect((await api.gateRun(session, "G2", "notes.domain")).status).toBe("fail");
    fixed = true;
    edit(session.root, IR("notes.domain"), (d) => (d.stateMachines[0].description = "The states a note goes through."));
    const after = await api.gateRun(session, "G2", "notes.domain");
    expect(after.status).toBe("needs-human");
    expect(api.findingList(session.root, "G2", "notes.domain").findings).toEqual([]);
  });
});

describe("G2, the gate that freezes an IR file", () => {
  it("layer 1 fails a state machine that is not total", async () => {
    const session = await briefed();
    edit(session.root, IR("notes.domain"), (d) => (d.stateMachines[0].ignored = []));
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.status).toBe("fail");
    expect(result.layers.map((l) => l.name)).toEqual(["deterministic"]);
    expect(result.layers[0]!.diagnostics.map((d) => d.ruleId)).toContain("machine/total");
    expect(session.provider.calls.filter((c) => c.label.startsWith("g2.")).length).toBe(0);
  });

  it("layer 1 fails when the brief has not passed G1, or changed after it did", async () => {
    const root = sampleCopy();
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["gate/brief"]);
    await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["gate/g1"]);
    await approveAs(session, "G1", "notes");
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.status).toBe("pass");
    edit(root, BRIEF, (b) => (b.title = "Notes, changed"));
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["gate/g1"]);
  });

  it("layer 1 fails an IR whose provider is not frozen, and a question overdue at G2", async () => {
    const session = await briefed();
    expect((await api.gateRun(session, "G2", "notes.feature")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["freeze/provider", "freeze/provider"]);
    const late = await interviewedThenApproved((b) => (b.openQuestions[0].closesAt = "G2"));
    expect((await api.gateRun(late, "G2", "notes.domain")).layers[0]!.diagnostics.map((d) => d.ruleId)).toEqual(["question/overdue"]);
    api.questionClose(late.root, "notes", "Q-1", { key: OWNER }, NOW());
    expect((await api.gateRun(late, "G2", "notes.domain")).layers[0]!.status).toBe("pass");
  });

  async function interviewedThenApproved(change: (brief: any) => void) {
    const session = await interviewed();
    edit(session.root, BRIEF, change);
    await approveAs(session, "G1", "notes");
    return session;
  }

  it("layer 1 fails when an entry of the decision log an approval saw is edited", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    edit(session.root, ".sherpa/decisions/notes.yaml", (log) => (log.entries[1].decision = "A note has only a title."));
    const result = await api.gateRun(session, "G2", "notes.note-store");
    expect(result.layers[0]!.diagnostics.map((d) => d.ruleId)).toContain("decisions/rewritten");
  });

  it("layer 2 fails on a rule violation with evidence; each rule gets its own call", async () => {
    const session = await briefed((call) =>
      call.label === "g2.rule:notes.domain:TR-1" ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "Note", quote: "A short text the user keeps.", reason: "A text in the file." }] } } : undefined,
    );
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.status).toBe("fail");
    expect(layer(result)).toBe("verifier: fail");
    expect(ids(result)).toEqual(["g2.rule:TR-1:Note"]);
    const labels = session.provider.calls.map((c) => c.label).filter((l) => l.startsWith("g2.rule:"));
    expect(labels).toEqual(["TR-1", "TR-2", "X-1", "X-2", "X-3", "X-4"].map((r) => `g2.rule:notes.domain:${r}`));
    const call = session.provider.calls.find((c) => c.label === "g2.rule:notes.domain:TR-2")!;
    expect(dataOf(call).map((d) => d.source)).toEqual([IR("notes.domain"), "rule TR-2"]);
    expect(call.messages[0]!.content).not.toContain("TR-1");
  });

  it("a rule violation whose quote is not in the file, or whose element does not exist, does not block: it is asked of a person (S2-02)", async () => {
    const session = await briefed((call) =>
      call.label === "g2.rule:notes.domain:TR-1"
        ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "Note", quote: "words that are not there", reason: "r" }, { verdict: "breaks", element: "Notebook", quote: "A short text the user keeps.", reason: "r" }, { verdict: "breaks", element: "Note", quote: "", reason: "r" }] } }
        : undefined,
    );
    const asking = await api.gateRun(session, "G2", "notes.domain");
    // Neither blocks: each is a question for a person before any packet is shown (S2-02).
    expect(asking.status).toBe("needs-human");
    expect(asking.packet).toBeUndefined();
    expect(asking.layers[1]!.findings.map((f) => [f.id, f.severity, f.status])).toEqual([["g2.rule:TR-1:Note", "advisory", "escalated"], ["g2.rule:TR-1:Notebook", "advisory", "escalated"]]);
    // No program could check either (a quote not in the file; an element the file does not have): the engine proposes to keep both.
    expect(keepAsked(session.root, "notes.domain")).toEqual([["g2.rule:TR-1:Note", "keep"], ["g2.rule:TR-1:Notebook", "keep"]]);
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.status).toBe("needs-human");
    expect((result.packet!["references"] as any).findings).toEqual(["g2.rule:TR-1:Note", "g2.rule:TR-1:Notebook"]);
  });

  it("an assertion its excerpt does not support becomes an assumption a person approves", async () => {
    const session = await briefed((call) => (call.label.startsWith("g2.fact:") ? { label: call.label, output: { verdict: "not_supported", quote: "", reason: "The excerpt gives no limit for the body." } } : undefined));
    writeFileSync(join(session.root, "page.txt"), "A title has at most 120 characters.");
    edit(session.root, IR("notes.domain"), (d) => {
      d.citations = [{ id: "cite1", url: "https://example.org/doc", version: "1", excerpt: "A title has at most 120 characters.", retrieved: "2026-12-10", snapshot: api.sourceHash(session.root, "page.txt") }];
      d.types[1].invariants[2].origin = { type: "documentation", ref: "cite1" };
    });
    expect((await api.gateRun(session, "G2", "notes.domain")).packet).toBeUndefined();
    expect(keepAsked(session.root, "notes.domain").map(([id]) => id)).toEqual(["g2.unsupported:types.Note.invariants.bodyLength"]);
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.status).toBe("needs-human");
    expect(result.packet!["assumptions"]).toEqual(["The body has at most 10,000 characters (stated as a fact from a document that does not say it: The excerpt gives no limit for the body)."]);
    const call = session.provider.calls.find((c) => c.label.startsWith("g2.fact:"))!;
    expect(dataOf(call).map((d) => d.source)).toEqual([`${IR("notes.domain")}#types.Note.invariants.bodyLength`, "citation cite1"]);
  });

  it("a requirement of the brief the IR is not shown to cover, and an element not shown to follow from its origin, are asked of a person (S2-02)", async () => {
    const session = await briefed((call) => {
      if (call.label === "g2.coverage:notes.feature:R-9") return { label: call.label, output: { covered: true, elements: ["retryEverything"], place: "NoteList", reason: "" } };
      if (call.label === "g2.trace:notes.feature:useCases.archiveNote") return { label: call.label, output: { supported: false, quote: "", reason: "The decision does not mention archiving." } };
      return undefined;
    });
    await freeze(session, "notes.domain", "notes.note-store");
    expect((await api.gateRun(session, "G2", "notes.feature")).packet).toBeUndefined();
    expect(keepAsked(session.root, "notes.feature").map(([id]) => id)).toEqual(["g2.uncovered:R-9:NoteList", "g2.untraced:useCases.archiveNote"]);
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(result.status).toBe("needs-human");
    expect((result.packet!["references"] as any).findings).toEqual(["g2.uncovered:R-9:NoteList", "g2.untraced:useCases.archiveNote"]);
    const coverage = session.provider.calls.filter((c) => c.label.startsWith("g2.coverage:notes.feature:"));
    expect(coverage.length).toBe(18);
    expect(dataOf(coverage[0]!).map((d) => d.source)).toEqual([IR("notes.feature"), IR("notes.domain"), IR("note-store.port"), ".sherpa/strings/notes.csv", "brief notes#R-1"]);
  });

  const probeAnswer = (change: (run: number, output: any) => void): Override => {
    let inner: ReturnType<typeof standIn> | undefined;
    return (call) => {
      if (!call.label.startsWith("g2.probe:notes.feature:")) return undefined;
      const root = rootOf.root!;
      inner ??= standIn(root);
      const output = JSON.parse(JSON.stringify((inner as any).respond(call).output));
      change(Number(call.label.split(":").at(-1)), output);
      return { label: call.label, output };
    };
  };
  const rootOf: { root?: string } = {};

  async function featureReady(override: Override) {
    const session = await briefed(override);
    rootOf.root = session.root;
    await freeze(session, "notes.domain", "notes.note-store");
    return session;
  }

  it("layer 3 catches an ambiguity: two readings of the same file that predict a scenario differently", async () => {
    const session = await featureReady(probeAnswer((run, output) => run === 2 && (output.predictions.find((p: any) => p.scenario === "saveFailsThenSucceeds").steps.at(-1).state = "editing")));
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(result.status).toBe("fail");
    expect(layer(result)).toBe("implementer-proxy probe: fail");
    expect(ids(result).filter((i) => i.startsWith("g2.ambiguous"))).toEqual(["g2.ambiguous:ios:saveFailsThenSucceeds", "g2.ambiguous:android:saveFailsThenSucceeds"]);
    expect(result.layers.at(-1)!.findings[0]!.evidence.detail).toMatch(/reading 1: .*; reading 2: .*; the core computes: /);
    expect(session.provider.calls.filter((c) => c.label.startsWith("g2.probe:notes.feature:")).map((c) => c.label)).toEqual(["ios:1", "ios:2", "android:1", "android:2"].map((s) => `g2.probe:notes.feature:${s}`));
  });

  it("layer 3 fails when both readings agree and differ from the reference semantics", async () => {
    const session = await featureReady(probeAnswer((_run, output) => (output.predictions[0].steps[0].state = "loading")));
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(result.status).toBe("fail");
    expect(ids(result)).toContain("g2.misread:ios:listShowsSavedNotes");
  });

  it("layer 3 turns every guess into a question for a person, whatever its flag and its element; the freeze waits for them (0161)", async () => {
    const session = await featureReady(
      probeAnswer((run, output) => {
        output.guesses.push({ element: "saveNote", checked: "none settles it", question: "No element has this ID.", observable: "two outcomes", blocking: true });
        output.guesses.push({ element: "NoteEdit", checked: "none settles it", question: "Where does the focus go when the editor opens?", observable: "two outcomes", blocking: false });
        if (run === 1) output.guesses.push({ element: "archiveNote", checked: "none settles it", question: "May the user archive while a save is running?", observable: "two outcomes", blocking: true });
      }),
    );
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(result.status).toBe("needs-human");
    const found = Object.fromEntries(result.layers.at(-1)!.findings.map((f) => [f.id, `${f.severity} ${f.status}`]));
    expect(found).toEqual({ "g2.guess:saveNote": "blocking escalated", "g2.guess:NoteEdit": "blocking escalated", "g2.guess:archiveNote": "blocking escalated" });
    const { frozen } = await freezeAs(session, "notes.feature");
    expect(frozen).toBeUndefined();
  });

  it("layer 3: a question about a file this one requires also goes to a person, who is told it means a new version of that file", async () => {
    const session = await featureReady(
      probeAnswer((_run, output) => {
        // Note is a type of notes.domain, which notes.feature requires; NoteEdit is a screen of the feature itself.
        output.guesses.push({ element: "Note", checked: "none settles it", question: "May a title hold a line break?", observable: "two outcomes", blocking: true });
        output.guesses.push({ element: "NoteEdit", checked: "none settles it", question: "Which input has the focus when the editor opens?", observable: "two outcomes", blocking: true });
      }),
    );
    const result = await api.gateRun(session, "G2", "notes.feature");
    const found = Object.fromEntries(result.layers.at(-1)!.findings.map((f) => [f.id, [f.severity, f.status, f.evidence.detail.split("; ").at(-1)]]));
    expect(found).toEqual({
      "g2.guess:Note": ["blocking", "escalated", "the element is in a file this one requires, which passed its own gate: answering it means a new version of that file"],
      "g2.guess:NoteEdit": ["blocking", "escalated", "the element is in the file"],
    });
  });

  it("layer 3 gives the probe the texts of the files a file requires, and tells it which file is under review", async () => {
    const session = await featureReady(() => undefined);
    await api.gateRun(session, "G2", "notes.feature");
    const call = session.provider.calls.find((c) => c.label === "g2.probe:notes.feature:ios:1")!;
    expect(dataOf(call).map((d) => d.source)).toEqual(expect.arrayContaining([".sherpa/strings/notes.csv", ".sherpa/ir/notes.domain.yaml"]));
    const asked = call.messages.map((m) => (typeof m.content === "string" ? m.content : "")).join("\n");
    expect(asked).toMatch(/The file under review is .sherpa\/ir\/notes.feature.yaml; the files it requires are frozen/);
    expect(asked).toMatch(/give one prediction for each numbered step of each, the start included/);
  });

  it("layer 3 fails when a target has no pack to read the file with", async () => {
    const session = await briefed(undefined, { packs: false });
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(layer(result)).toBe("implementer-proxy probe: fail");
    expect(result.layers.at(-1)!.diagnostics.map((d) => d.ruleId)).toEqual(["probe/pack", "probe/pack"]);
  });

  it("layer 1 measures the scenarios: it changes the IR a little at a time and tells the approver which changes no scenario notices", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store");
    const result = await api.gateRun(session, "G2", "notes.feature");
    const mutation = result.packet!["mutants"] as { score: number; tried: number; noticed: number; unnoticed: string[] };
    expect(mutation).toMatchObject({ tried: 87, noticed: 78, score: 0.897 });
    expect(mutation.unnoticed).toContain("If “Leave after saving” on Note editor led to another state, no scenario would notice.");
    const unnoticed = (result.packet!["references"] as any).unnoticed as string[];
    expect(unnoticed).toContain("retarget:NoteEdit.leaveAfterSave");
    // The scenario invalidEditIsRejected, added at 0.2.0 of the sample, notices this one.
    expect(unnoticed).not.toContain("dropCheck:editNote.validateChanged");
    const warnings = result.layers[0]!.diagnostics.filter((d) => d.ruleId === "scenario/mutation-survivor");
    expect(warnings).toHaveLength(9);
    expect(warnings.every((d) => d.severity === "warning" && d.file === IR("notes.feature"))).toBe(true);
    expect(result.layers[0]!.status).toBe("pass");
  });

  it("layer 1 fails when the scenarios notice fewer changes than limits.mutationScore asks for, before any model is called", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store");
    edit(session.root, ".sherpa/config.yaml", (c) => (c.limits.mutationScore = 0.95));
    const high = await api.gateRun(session, "G2", "notes.feature");
    expect(layer(high)).toBe("deterministic: fail");
    expect(high.layers[0]!.diagnostics.filter((d) => d.severity === "error").map((d) => d.ruleId)).toEqual(["scenario/mutation"]);
    expect(high.layers[0]!.diagnostics.find((d) => d.ruleId === "scenario/mutation")!.message).toMatch(/78 of 87 small changes to the IR \(90%\); limits.mutationScore asks for 95%/);

    // Fewer scenarios notice less: with three scenarios of eleven, far less is noticed.
    edit(session.root, ".sherpa/config.yaml", (c) => delete c.limits.mutationScore);
    const before = mutationReport(Workspace.load(session.root), Workspace.load(session.root).file("notes.feature")!);
    edit(session.root, IR("notes.feature"), (f) => (f.scenarios = f.scenarios.slice(0, 3)));
    const ws = Workspace.load(session.root);
    const after = mutationReport(ws, ws.file("notes.feature")!);
    expect(after.total).toBe(before.total);
    expect(after.score).toBeLessThan(before.score);
    expect(after.survivors.length).toBeGreaterThan(before.survivors.length);
  });

  it("a file without scenarios has nothing to measure, and a change that cannot run is left out of the score", async () => {
    const ws = Workspace.load(sampleCopy());
    expect(mutationReport(ws, ws.file("notes.domain")!)).toEqual({ total: 0, caught: 0, invalid: 0, survivors: [], score: 1, unobservable: [], equivalent: [] });
    expect(mutantsOf(ws.file("notes.feature")!).map((m) => m.id)).toContain("negateGuard:NoteEdit.saveNew");
  });

  it("layer 4: the high-risk reviewer reads a high-risk file and no other; a finding blocks only with words a program finds in the file", async () => {
    const finding = (quote: string, blocking: boolean) => ({ element: "save", area: "data", source: ".sherpa/ir/note-store.port.yaml", quote, blocking, reason: "A crash between two writes loses the note." });
    let answer: unknown[] = [];
    const session = await briefed((call) => (call.label === "g2.risk:notes.note-store" ? { label: call.label, output: { findings: answer } } : undefined));
    const calls = () => session.provider.calls.filter((c) => c.label.startsWith("g2.risk:")).map((c) => c.label);
    await api.gateRun(session, "G2", "notes.domain");
    expect(calls()).toEqual([]);
    expect((await api.gateRun(session, "G2", "notes.domain")).layers[3]).toMatchObject({ name: "risk-based review", status: "pass", note: "not required: this file is not high risk" });
    await freeze(session, "notes.domain");

    // Two findings the reviewer calls blocking. One quotes words that are in the file and blocks; the other quotes
    // words that are not there and is advice for the approver.
    answer = [finding("Stores a note.", true), { ...finding("words that are not there", true), element: "list" }];
    const result = await api.gateRun(session, "G2", "notes.note-store");
    expect(calls()).toEqual(["g2.risk:notes.note-store"]);
    expect(session.provider.calls.find((c) => c.label === "g2.risk:notes.note-store")!.model).toBe("claude-fable-5-2");
    expect(result.layers.map((l) => l.status)).toEqual(["pass", "pass", "pass", "fail"]);
    expect(result.layers[3]!.findings.map((f) => [f.id, f.layer, f.severity])).toEqual([["g2.risk:data:save", "risk", "blocking"], ["g2.risk:data:list", "risk", "advisory"]]);
  });

  it("a lowered risk level is shown to the approver, and the file is still reviewed as high risk", async () => {
    const session = await briefed();
    edit(session.root, IR("notes.domain"), (d) => (d.risk = { level: "high", reasons: ["concurrency"] }));
    await api.gateRun(session, "G2", "notes.domain");
    await freeze(session, "notes.domain");
    api.irBump(session.root, "notes.domain", "patch");
    edit(session.root, IR("notes.domain"), (d) => (d.risk = { level: "low" }));
    const before = session.provider.calls.filter((c) => c.label === "g2.risk:notes.domain").length;
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(session.provider.calls.filter((c) => c.label === "g2.risk:notes.domain").length).toBe(before + 1);
    expect((result.packet!["references"] as any).risk).toMatchObject({ level: "low", lowered: { from: "high", to: "low" }, review: "run" });
    expect(result.packet!["risk"]).toMatch(/^The risk is low; it was high in the last frozen version; the high-risk reviewer read it/);
    expect((result.packet!["exception"] as any).reasons).toContain("Its risk was lowered from high to low.");
  });

  it("a high-risk file the reviewer has nothing to say about goes on to the person, who is told the review ran", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    const result = await api.gateRun(session, "G2", "notes.note-store");
    expect(result.layers.map((l) => l.status)).toEqual(["pass", "pass", "pass", "pass", "needs-human"]);
    expect((result.packet!["references"] as any).risk).toMatchObject({ level: "high", review: "run" });
    expect(result.packet!["risk"]).toContain("the high-risk reviewer read it: 0 finding(s), none blocking");
    expect((result.packet!["exception"] as any).reasons).toContainEqual(expect.stringContaining("It is a port to code people write (rung L4)"));
  });

  it("layer 5 waits for a flow's green light, and shows the behavior packet, in words, not the file", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain", "notes.note-store");
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(layer(result)).toBe("green light: needs-human");
    expect(Object.keys(result.packet!).sort()).toEqual(["assumptions", "changes", "exception", "findings", "intent", "kind", "ladder", "mutants", "questions", "references", "risk", "scenarios", "since", "subject", "unchangedScenarios", "unrendered", "version"]);
    expect(result.packet).toMatchObject({ kind: "behavior", subject: "Notes, a feature", since: null, exception: null, unrendered: [] });
    expect((result.packet!["ladder"] as string[])[0]).toMatch(/^To the editor, new note is at rung L1, because .*motion token/);
    // Every written scenario is told, as given, when and then.
    expect((result.packet!["scenarios"] as any[]).length).toBe(12);
    const shown = await api.gatePacket(session, "G2", "notes.feature");
    expect(lintPacket((shown as any).text, new Words(Workspace.load(session.root), Workspace.load(session.root).file("notes.feature")!).ids)).toEqual([]);
    expect((shown as any).text).not.toContain("guard:");
  });

  it("a green light is bound to the file's hash: a change voids it, and nothing freezes without it", async () => {
    const session = await briefed();
    expect((await freezeAs(session, "notes.domain")).frozen).toBeUndefined();
    await approveAs(session, "G2", "notes.domain");
    expect((await api.gateRun(session, "G2", "notes.domain")).status).toBe("pass");
    edit(session.root, IR("notes.domain"), (d) => (d.types[1].invariants[1].expr = "size(note.title) <= 200"));
    const after = await freezeAs(session, "notes.domain");
    expect(after.result.status).toBe("needs-human");
    expect(after.frozen).toBeUndefined();
  });

  it("a run that stopped resumes from what is on disk without paying again", async () => {
    const session = await briefed();
    await api.gateRun(session, "G2", "notes.domain");
    const paid = session.provider.calls.length;
    const again = { ...session, provider: standIn(session.root), runId: "second" };
    expect((await api.gateRun(again, "G2", "notes.domain")).status).toBe("needs-human");
    expect(again.provider.calls.length).toBe(0);
    expect(paid).toBeGreaterThan(0);
  });
});

describe("G1 and what the brief leaves out", () => {
  it("tells the verifier that an out-of-scope statement is an exclusion, in the trace check and in the contradiction check", async () => {
    const { briefed } = await import("./support/stand-in.js");
    const session = await briefed();
    const trace = session.provider.calls.filter((c) => c.label.startsWith("g1.trace:notes:X-"));
    expect(trace.length).toBeGreaterThan(0);
    for (const call of trace) expect(call.messages[0]!.content).toMatch(/^The brief lists this statement as out of scope\. It is supported when the source says that this is excluded, postponed or not wanted\./);
    const other = session.provider.calls.find((c) => c.label.startsWith("g1.trace:notes:R-"))!;
    expect(other.messages[0]!.content).toMatch(/^The statement:/);
    const listed = session.provider.calls.find((c) => c.label === "g1.contradictions:notes")!.messages[0]!.content as string;
    expect(listed).toMatch(/X-1: Out of scope, not to be built: /);
  });
});
