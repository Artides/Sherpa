import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { asked, blocking, findingDecisions, loadFindings, mergeFindings, settle, type Flag } from "../src/core/gates/findings.js";
import { elementHashOf } from "../src/core/gates/g2.js";
import { policyInputs, policyVerdict } from "../src/core/policy.js";
import { provenanceOf } from "../src/core/change/clarified.js";
import { Workspace } from "../src/core/workspace.js";
import { IR, NOW, briefed, edit, freeze, type Override } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

/** S2-02: what a judge of G2 finds and does not block is a question for a person during iteration. */

const flag = (over: Partial<Flag> = {}): Flag => ({ id: "g2.rule:TR-2:loadError", check: "g2.rule", layer: "verifier", element: "loadError", message: "loadError breaks TR-2", evidence: { kind: "quote", quote: "id: loadError" }, blocks: true, verified: false, ...over });

describe("findings that do not block are asked of a person (S2-02)", () => {
  it("flags of one ID are one finding: the blocking one wins, else the first, and what was merged is counted", () => {
    const out = settle([flag({ verified: false, message: "first" }), flag({ verified: true, message: "blocks" }), flag({ verified: false, message: "third" })]);
    expect(out.kept).toHaveLength(1);
    expect(out.kept[0]).toMatchObject({ severity: "blocking", message: "blocks", merged: 2 });
    expect(out.kept[0]!.advisoryWhy).toBeUndefined();
    const advice = settle([flag({ blocks: false, verified: true, message: "first" }), flag({ blocks: false, message: "second" })]);
    expect(advice.kept[0]).toMatchObject({ severity: "advisory", message: "first", merged: 1 });
  });

  it("at G2 a finding that does not block is escalated at once to a person, with the file it names and a proposed answer; at G3 it stays advice", async () => {
    const session = await briefed();
    const merged = mergeFindings(session.root, "G2", "notes.feature", "sha256:1", settle([flag(), flag({ id: "g2.untraced:a", check: "g2.untraced", element: "a", blocks: false, verified: true }), flag({ id: "g2.rule:TR-2:Note", element: "Note", about: "notes.domain", why: "element-not-own" })]), ["verifier"], 2, NOW());
    expect(merged.map((f) => [f.id, f.severity, f.status, f.ask])).toEqual([
      // A program did not find the quote: the engine proposes to keep the IR as it is.
      ["g2.rule:TR-2:loadError", "advisory", "escalated", { about: "notes.feature", proposed: "keep" }],
      // A program found it, the check never blocks: the engine proposes to change the IR.
      ["g2.untraced:a", "advisory", "escalated", { about: "notes.feature", proposed: "change" }],
      // An element of a required file: the question is about that file.
      ["g2.rule:TR-2:Note", "advisory", "escalated", { about: "notes.domain", proposed: "keep" }],
    ]);
    expect(asked(merged).map((f) => f.id)).toEqual(merged.map((f) => f.id));
    expect(merged[0]!.rounds.at(-1)!.evidence).toMatch(/S2-02/);
    // The author does not answer it: only a person does.
    expect(() => api.findingAnswer(session.root, "G2", "notes.feature", "g2.rule:TR-2:loadError", "reject", "no")).toThrow(/a question for a person/);
    const g3 = mergeFindings(session.root, "G3", "notes.feature@ios", "sha256:1", settle([flag({ id: "g3.skill:x:y", check: "g3.skill" })]), ["verifier"], 2, NOW());
    expect(g3.map((f) => [f.severity, f.status, f.ask])).toEqual([["advisory", "open", undefined]]);
  });

  it("the person keeps the IR with what answers it, or has it changed; each answer is kept for calibration, and holds while the element does not change", async () => {
    const session = await briefed();
    const v1 = Workspace.load(session.root).file("notes.feature")!.data;
    const twice = () => settle([flag(), flag({ id: "g2.untraced:loadError", check: "g2.untraced", blocks: false, verified: true })]);
    mergeFindings(session.root, "G2", "notes.feature", "sha256:1", twice(), ["verifier"], 2, NOW(), elementHashOf(v1));
    const decide = (id: string, action: "uphold" | "dismiss", reason: string) => api.findingDecide(session.root, "G2", "notes.feature", id, action, reason, OWNER, NOW());
    expect(() => decide("g2.rule:TR-2:loadError", "dismiss", "It is fine.")).toThrow(/answered by/);
    decide("g2.rule:TR-2:loadError", "dismiss", "answered by the screen's states: an error state offers no retry by design");
    decide("g2.untraced:loadError", "uphold", "Say where the error text comes from.");
    expect(findingDecisions(session.root).map((d) => [d["finding"], d["decision"], d["proposed"], d["about"]])).toEqual([
      ["g2.rule:TR-2:loadError", "keep", "keep", "notes.feature"],
      ["g2.untraced:loadError", "change", "change", "notes.feature"],
    ]);
    // A finding a person had changed holds the gate until the reviser changes the IR (it reads it as an upheld finding).
    const after = loadFindings(session.root, "G2", "notes.feature");
    expect(blocking(after).map((f) => f.id)).toEqual(["g2.untraced:loadError"]);
    expect(asked(after)).toEqual([]);
    // Raised again on the same element, the answers hold; the file changed elsewhere does not ask again.
    const again = mergeFindings(session.root, "G2", "notes.feature", "sha256:2", twice(), ["verifier"], 2, NOW(), elementHashOf(v1));
    expect(again.map((f) => [f.id, f.status])).toEqual([["g2.rule:TR-2:loadError", "dismissed"], ["g2.untraced:loadError", "upheld"]]);
  });

  it("G2 asks every question of one review at once: a layer that only asks goes on to the next, and no packet is shown before the answers", async () => {
    const session = await briefed((call) =>
      call.label === "g2.rule:notes.domain:TR-1" ? { label: call.label, output: { subjects: [{ verdict: "breaks", element: "Note", quote: "words that are not there", reason: "r" }] } } : undefined,
    );
    edit(session.root, IR("notes.domain"), (d) => d);
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.layers.map((l) => [l.name, l.status])).toEqual([["deterministic", "pass"], ["verifier", "needs-human"], ["implementer-proxy probe", "pass"], ["risk-based review", "pass"], ["green light", "needs-human"]]);
    expect(result.layers.at(-1)!.note).toMatch(/g2.rule:TR-1:Note/);
    expect(result.packet).toBeUndefined();
    // The probe ran in the same review.
    expect(session.provider.calls.some((c) => c.label.startsWith("g2.probe:notes.domain"))).toBe(true);
  });
});

/** S2-03: coverage names the element where a requirement of the brief should live, and asks it of a person there. */
describe("coverage named at the element (S2-03, J-2)", () => {
  const gap = (place: string, reason = "The files do not say it.") => ({ covered: false, elements: [], place, reason });
  const coverage = (file: string, answers: Record<string, ReturnType<typeof gap>>): Override => (call) => {
    const [kind, ir, requirement] = call.label.split(":");
    return kind === "g2.coverage" && ir === file && answers[requirement!] ? { label: call.label, output: answers[requirement!] } : undefined;
  };
  const asked = (root: string, ir: string) => loadFindings(root, "G2", ir).filter((f) => f.check === "g2.coverage").map((f) => [f.id, f.element, f.ask?.about, f.advisoryWhy ?? null]);

  it("a feature's gap is a question at the element the judge names: its own, a required file's, or the feature when none is named", async () => {
    const session = await briefed(coverage("notes.feature", { "R-9": gap("NoteList"), "R-5": gap("NoteLifecycle"), "R-11": gap(""), "R-12": gap("aPlaceThatIsNot") }));
    await freeze(session, "notes.domain", "notes.note-store");
    const result = await api.gateRun(session, "G2", "notes.feature");
    expect(result.status).toBe("needs-human");
    expect(asked(session.root, "notes.feature")).toEqual([
      ["g2.uncovered:R-5:NoteLifecycle", "NoteLifecycle", "notes.domain", "element-not-own"],
      ["g2.uncovered:R-9:NoteList", "NoteList", "notes.feature", "by-design"],
      ["g2.uncovered:R-11:notes.feature", "notes.feature", "notes.feature", "by-design"],
      ["g2.uncovered:R-12:notes.feature", "notes.feature", "notes.feature", "by-design"],
    ]);
    expect(loadFindings(session.root, "G2", "notes.feature").find((f) => f.id === "g2.uncovered:R-9:NoteList")!.evidence.detail).toContain("with a retry action");
  });

  it("a domain file is asked about every statement of its brief: a gap at one of its elements is its question; a statement that asks nothing of it is none", async () => {
    const session = await briefed(coverage("notes.domain", { "R-5": gap("NoteLifecycle"), "R-9": gap("") }));
    await api.gateRun(session, "G2", "notes.domain");
    expect(session.provider.calls.filter((c) => c.label.startsWith("g2.coverage:notes.domain:")).length).toBe(18);
    expect(asked(session.root, "notes.domain")).toEqual([["g2.uncovered:R-5:NoteLifecycle", "NoteLifecycle", "notes.domain", "by-design"]]);
  });

  it("P4 and the gate agree: an open coverage question fails P4 and holds G2 before its packet; the person's answer settles both; a question asked at once is no exhausted round (P8)", async () => {
    const session = await briefed(coverage("notes.domain", { "R-5": gap("NoteLifecycle") }));
    const verdict = async () => {
      const result = await api.gateRun(session, "G2", "notes.domain");
      const ws = Workspace.load(session.root);
      const v = policyVerdict(policyInputs(ws, ws.file("notes.domain")!, result), { approval: null, at: NOW().toISOString() });
      const of = (id: string) => v.conditions.find((c) => c.id === id)!;
      // G2 always ends waiting for the green light (0183): what a question holds back is the packet.
      return { gate: result.status, packet: result.packet !== undefined, p4: of("P4").holds, p4why: of("P4").evidence, p8: of("P8").holds };
    };
    const open = await verdict();
    expect(open).toMatchObject({ gate: "needs-human", packet: false, p8: "holds" });
    expect(open.p4).not.toBe("holds");
    expect(JSON.stringify(open.p4why)).toContain("g2.uncovered:R-5:NoteLifecycle");
    api.findingDecide(session.root, "G2", "notes.domain", "g2.uncovered:R-5:NoteLifecycle", "dismiss", "answered by NoteLifecycle's transitions: archived is final", OWNER, NOW());
    expect(await verdict()).toMatchObject({ gate: "needs-human", packet: true, p4: "holds", p8: "holds" });
  });
});

describe("where an answer came from (S2-04)", () => {
  it("a person's \"answered by …\" names a team rule, the decision log, the brief, a convention or a pack; else it is the person's own word", () => {
    expect(provenanceOf("answered by TR-2: every failure offers a way forward")).toEqual({ kind: "rule", ref: "TR-2" });
    expect(provenanceOf("answered by D-003, archived is final")).toEqual({ kind: "decision", ref: "D-003" });
    expect(provenanceOf("answered by R-9 of the brief")).toEqual({ kind: "brief", ref: "R-9" });
    expect(provenanceOf("answered by C-001")).toEqual({ kind: "convention", ref: "C-001" });
    expect(provenanceOf("answered by the iOS pack's list rule")).toEqual({ kind: "pack" });
    expect(provenanceOf("answered by what the screen shows")).toEqual({ kind: "person" });
  });
});
