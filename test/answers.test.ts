import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { answerProblem, answerRoles } from "../src/core/answers.js";
import { loadApprovers } from "../src/core/approvers.js";
import { mergeFindings, settle } from "../src/core/gates/findings.js";
import { readLog } from "../src/core/ir/operations.js";
import { conventionProblems, conventionsHash, loadConventions } from "../src/core/spec/conventions.js";
import { authorsEntries, loadLog } from "../src/core/spec/decisions.js";
import { IR, NOW, briefed, sampleCopy } from "./support/stand-in.js";
import { OWNER, REVIEWER, STRANGER } from "./support/signers.js";

const LOG = ".sherpa/decisions/notes.yaml";
const last = (root: string) => loadLog(root, "notes")!.entries.at(-1)!;
const rewrite = (root: string, change: (log: any) => void) => {
  const log = parse(readFileSync(join(root, LOG), "utf8"));
  change(log);
  writeFileSync(join(root, LOG), stringify(log, { lineWidth: 0 }));
};

describe("signed answers", () => {
  it("a person's answer is a log entry signed with their key, and a change to it after the signature shows", async () => {
    const { root } = await briefed();
    const { decision } = api.questionClose(root, "notes", "Q-1", { key: OWNER, answer: "Yes, sorted by date." }, NOW());
    const entry = last(root);
    expect(entry).toMatchObject({ id: decision, closes: "Q-1", by: "sample-developer", at: NOW().toISOString(), signer: expect.stringMatching(/^SHA256:/) });
    expect(answerProblem(entry, loadApprovers(root))).toBeUndefined();
    rewrite(root, (log) => (log.entries.at(-1).decision = "Something else."));
    expect(answerProblem(last(root), loadApprovers(root))).toMatch(/changed after it was signed/);
    // An entry from before M6b has no signature: it is read as it was, and reported as unsigned where a signature is needed.
    expect(answerProblem(loadLog(root, "notes")!.entries[0]!, loadApprovers(root))).toBe("it is not signed");
  });

  it("only a key of the approvers file, with a role that may give the answer, signs one", async () => {
    const { root } = await briefed();
    expect(() => api.questionClose(root, "notes", "Q-1", { key: STRANGER }, NOW())).toThrow(/is not in the approvers file/);
    // An open question of the brief is the owner's to close; the Android reviewer is no owner.
    expect(() => api.questionClose(root, "notes", "Q-1", { key: REVIEWER }, NOW())).toThrow(/Android Reviewer has none of the roles that may give this answer: owner/);
    expect(() => api.decisionAdd(root, "notes", "The list is sorted by title.", { key: REVIEWER }, NOW())).toThrow(/none of the roles/);
    // A finding of G3 on Android is decided by who may approve that gate: the reviewer is its platform expert.
    expect(answerRoles({ gate: "G3", artifact: "notes.feature@android" })).toEqual(["owner", "platform-expert:android"]);
    expect(answerRoles({ gate: "G2", artifact: "notes.note-store", portOf: "notes.note-store" })).toEqual(["owner", "port-owner:notes.note-store"]);
  });

  it("a person decides an escalated finding with their key, and the decision is signed", async () => {
    const session = await briefed();
    const id = "g2.rule:TR-2:NoteLifecycle";
    const flag = { id, check: "TR-2", layer: "verifier" as const, element: "NoteLifecycle", message: "No way forward.", evidence: { kind: "quote" as const, quote: "Archived is final" }, blocks: true, verified: true };
    for (const evidence of ["D-003 decides it.", "D-003 decides it, again."]) {
      mergeFindings(session.root, "G2", "notes.domain", "sha256:x", settle([flag]), ["verifier"], 2, NOW());
      api.findingAnswer(session.root, "G2", "notes.domain", id, "reject", evidence, NOW());
    }
    mergeFindings(session.root, "G2", "notes.domain", "sha256:x", settle([flag]), ["verifier"], 2, NOW());
    expect(() => api.findingDecide(session.root, "G2", "notes.domain", id, "dismiss", "Archiving is no failure.", STRANGER, NOW())).toThrow(/not in the approvers file/);
    api.findingDecide(session.root, "G2", "notes.domain", id, "dismiss", "Archiving is no failure.", OWNER, NOW());
    expect(answerProblem(last(session.root), loadApprovers(session.root))).toBeUndefined();
  });
});

describe("conventions", () => {
  it("are born only from a signed answer to a question, and each names the answer it comes from", async () => {
    const { root } = await briefed();
    const closed = api.questionClose(root, "notes", "Q-1", { key: OWNER, answer: "Sorted by date.", convention: "Lists of notes are sorted by the last change, newest first." }, NOW());
    expect(closed.convention).toBe("C-001");
    expect(loadConventions(root).entries).toEqual([{ id: "C-001", text: "Lists of notes are sorted by the last change, newest first.", from: `notes#${closed.decision}`, at: NOW().toISOString() }]);
    expect(conventionProblems(root)).toEqual([]);
    // The answer changed after its signature: the convention no longer counts.
    rewrite(root, (log) => (log.entries.at(-1).decision = "Sorted by title."));
    expect(conventionProblems(root)).toEqual([{ id: "C-001", message: expect.stringMatching(/does not count: the signature does not hold/) }]);
  });

  it("a convention that names an unsigned decision, or one that answers no question, is reported", () => {
    const root = sampleCopy();
    writeFileSync(join(root, ".sherpa/conventions.yaml"), stringify({ entries: [{ id: "C-001", text: "Written by hand.", from: "notes#D-001", at: NOW().toISOString() }] }));
    expect(conventionProblems(root)[0]!.message).toMatch(/answers no question|not signed/);
  });

  it("the reviser reads the conventions, and the operation log records which ones it wrote under", async () => {
    const finding = { id: "g2.rule:TR-2:loadError", check: "TR-2", layer: "verifier" as const, element: "loadError", message: "No way forward.", evidence: { kind: "quote" as const, quote: "id: loadError" }, blocks: true, verified: true };
    const session = await briefed((call) =>
      call.label.startsWith("ir.revise:") ? { label: call.label, output: { answers: [{ finding: finding.id, exit: "patch", evidence: "", question: "", options: [], default: "" }], operations: [{ file: IR("notes.feature"), op: "replace", at: "description", yaml: "The notes, listed and edited." }] } } : undefined,
    );
    api.questionClose(session.root, "notes", "Q-1", { key: OWNER, convention: "A failure message always offers a way forward." }, NOW());
    const hash = conventionsHash(session.root);
    expect(hash).toMatch(/^sha256:/);
    mergeFindings(session.root, "G2", "notes.feature", "sha256:seeded", settle([finding]), ["verifier"], 2, NOW());
    await api.irRevise(session, "notes.feature");
    const call = session.provider.calls.find((c) => c.label === "ir.revise:notes.feature")!;
    expect(String(call.messages[0]!.content)).toContain("A failure message always offers a way forward.");
    expect(readLog(session.root, IR("notes.feature")).at(-1)).toMatchObject({ role: "irReviser", conventions: hash });
  });
});

describe("the two sides of the decision log", () => {
  it("the authors of the IR read the spec side, and a code entry only when it names what it touches", () => {
    const root = sampleCopy();
    api.decisionAdd(root, "notes", "On iOS the list uses a diffable data source.", { side: "code", key: OWNER }, NOW());
    api.decisionAdd(root, "notes", "On Android the editor saves on back, as the platform expects.", { side: "code", touches: ["NoteEdit.leaveAfterSave"], key: OWNER }, NOW());
    const log = loadLog(root, "notes")!;
    const read = authorsEntries(log).map((e) => e["decision"]);
    expect(read).toContain("On Android the editor saves on back, as the platform expects.");
    expect(read).not.toContain("On iOS the list uses a diffable data source.");
    // The decision on a finding of G3 is about code, though it was written before the log had sides.
    const g3 = log.entries.filter((e) => String(e["closes"] ?? "").startsWith("g3.")).length;
    expect(read.length).toBe(log.entries.length - 1 - g3);
  });
});
