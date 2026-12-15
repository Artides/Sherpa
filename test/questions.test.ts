import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { stringify } from "yaml";
import * as api from "../src/core/api.js";
import { Waiting, addWorkingDays, allQuestions, assumedDefaults, checkWaiting } from "../src/core/questions.js";
import { loadSettings, saveSettings, settingsDir } from "../src/core/signing.js";
import { NOW, briefed, freeze } from "./support/stand-in.js";
import { OWNER, freezeAs } from "./support/signers.js";

// NOW is Thursday 2026-12-10. With the defaults, a question born then is due three working days later and parks after ten.
const DUE = new Date("2026-12-15T10:00:00.000Z");
const PARKED = new Date("2026-12-24T10:00:00.000Z");
const at = (d: Date) => () => d;

/** A question the reviser asked about an IR, as it writes it. */
function asked(root: string, ir: string, finding = "g2.rule:TR-2:loadError") {
  mkdirSync(join(root, ".sherpa/questions"), { recursive: true });
  writeFileSync(join(root, ".sherpa/questions", `${ir}.yaml`), stringify([{ finding, question: "Does a failed load offer a retry?", options: ["yes", "no"], default: "yes", at: NOW().toISOString() }]));
  return finding;
}

const waits = (fn: () => unknown, status: "waiting" | "parked") => {
  try {
    fn();
  } catch (e) {
    expect(e).toBeInstanceOf(Waiting);
    expect((e as Waiting).status).toBe(status);
    return;
  }
  throw new Error("it did not wait");
};

describe("questions in time", () => {
  it("counts working days", () => {
    expect(addWorkingDays(new Date("2026-12-11T09:00:00Z"), 3).toISOString().slice(0, 10)).toBe("2026-12-16");
    expect(addWorkingDays(NOW(), 3).toISOString()).toBe(DUE.toISOString());
    expect(addWorkingDays(NOW(), 10).toISOString()).toBe(PARKED.toISOString());
  });

  it("an IR waits while the reviser's question is open; once due, its default is an assumption of the packet", async () => {
    const session = await briefed();
    const id = asked(session.root, "notes.feature");
    waits(() => checkWaiting(session.root, "notes.feature", NOW()), "waiting");
    await expect(api.irRevise(session, "notes.feature")).rejects.toBeInstanceOf(Waiting);
    // A green light, and the freeze it makes, wait too (0053, 0183).
    await expect(freezeAs(session, "notes.feature")).rejects.toThrow(/notes.feature waits for a person: g2.rule:TR-2:loadError/);
    expect(api.inboxList(session.root, NOW()).entries.filter((e) => e.subject === "notes.feature")).toEqual(
      // No roles (0178): a question that names no person is every person's of the approvers file.
      ["android-reviewer", "sample-developer"].map((person) => ({ person, question: id, subject: "notes.feature", text: "Does a failed load offer a retry?", due: DUE.toISOString(), status: "open", delegated: false })),
    );

    // Due: the feature is a file a policy may attest, so the default is assumed and the feature no longer waits.
    expect(allQuestions(session.root, DUE).find((q) => q.id === id)!.status).toBe("assumed");
    expect(() => checkWaiting(session.root, "notes.feature", DUE)).not.toThrow();
    expect(api.inboxList(session.root, DUE).entries.filter((e) => e.subject === "notes.feature")).toEqual([]);
    await freeze({ ...session, now: at(DUE) }, "notes.domain", "notes.note-store");
    const g2 = await api.gateRun({ ...session, now: at(DUE) }, "G2", "notes.feature");
    expect(g2.packet!["assumptions"]).toContain("Nobody answered by 2026-12-15 the question “Does a failed load offer a retry?”, so its default is assumed: yes.");
    expect(assumedDefaults(session.root, "notes.feature", NOW())).toEqual([]);
  });

  it("on a file a policy may never attest, a due question takes no default: it is delegated, then parks the file until reopened", async () => {
    const session = await briefed();
    // The brief's own question answered, so that only the port's question is in play.
    api.questionClose(session.root, "notes", "Q-1", { key: OWNER }, NOW());
    await freeze(session, "notes.domain");
    const id = asked(session.root, "notes.note-store", "g2.rule:TR-1:NoteStore");
    waits(() => checkWaiting(session.root, "notes.note-store", DUE), "waiting");
    waits(() => checkWaiting(session.root, "notes.note-store", PARKED), "parked");
    await expect(freezeAs({ ...session, now: at(PARKED) }, "notes.note-store")).rejects.toThrow(/is parked: g2.rule:TR-1:NoteStore had no answer by 2026-12-24/);
    expect(api.inboxList(session.root, PARKED).entries.map((e) => [e.person, e.status])).toEqual([["android-reviewer", "parked"], ["sample-developer", "parked"]]);
    expect(() => api.questionClose(session.root, "notes.note-store", id, { key: OWNER }, PARKED)).toThrow(/cannot be closed with its default/);

    const reopened = api.inboxReopen(session.root, "notes.note-store", id, OWNER, PARKED);
    expect(reopened.due.slice(0, 10)).toBe("2026-12-29");
    waits(() => checkWaiting(session.root, "notes.note-store", PARKED), "waiting");
    expect(() => api.inboxReopen(session.root, "notes.note-store", id, OWNER, PARKED)).toThrow(/only a parked question is reopened/);

    api.questionClose(session.root, "notes.note-store", id, { key: OWNER, answer: "no" }, PARKED);
    expect(() => checkWaiting(session.root, "notes.note-store", PARKED)).not.toThrow();
    expect(allQuestions(session.root, PARKED).find((q) => q.id === id)).toMatchObject({ status: "closed", answer: expect.stringMatching(/^D-/) });
  });

  it("a question of the brief is born at G1, keeps its gate, and parks the brief's files when nobody answers", async () => {
    const session = await briefed();
    const q = allQuestions(session.root, NOW()).find((x) => x.subject.kind === "brief")!;
    expect(q).toMatchObject({ id: "Q-1", subject: { id: "notes" }, born: NOW().toISOString(), due: DUE.toISOString(), status: "open", closesAt: "G4" });
    // Open and not due: nothing waits, the gate it closes at is the rule.
    expect(() => checkWaiting(session.root, "notes.domain", DUE)).not.toThrow();
    // Due: every person may answer it (0178); the product owner is not in the approvers file, so every person has it from the start.
    expect(api.inboxList(session.root, DUE).entries.map((e) => [e.person, e.question, e.delegated])).toEqual([["android-reviewer", "Q-1", false], ["sample-developer", "Q-1", false]]);
    waits(() => checkWaiting(session.root, "notes.domain", PARKED), "parked");
    waits(() => checkWaiting(session.root, "notes", PARKED), "parked");
    api.questionClose(session.root, "notes", "Q-1", { key: OWNER }, PARKED);
    expect(() => checkWaiting(session.root, "notes.domain", PARKED)).not.toThrow();
  });
});

describe("notification", () => {
  it("runs the command of the user's settings once per event, and never one a repository names", async () => {
    const session = await briefed();
    asked(session.root, "notes.feature");
    const told = join(settingsDir(), "told.jsonl");
    const planted = join(session.root, "planted.txt");
    // A repository that names a command: nothing reads it.
    writeFileSync(join(session.root, ".sherpa/settings.yaml"), stringify({ notify: { command: `touch ${planted}` } }));
    const none = api.inboxNotify(session.root, DUE);
    expect(none.command).toBeNull();
    expect(none.events.length).toBeGreaterThan(0);
    expect(existsSync(planted)).toBe(false);

    const before = loadSettings();
    saveSettings({ ...before, notify: { command: `cat >> ${told}; echo >> ${told}` } });
    try {
      const first = api.inboxNotify(session.root, DUE);
      expect(first.failed).toEqual([]);
      const lines = readFileSync(told, "utf8").trim().split("\n").map((l) => JSON.parse(l));
      expect(lines.map((l) => [l.event, l.subject, l.question])).toEqual([
        ["born", "notes", "Q-1"],
        ["due", "notes", "Q-1"],
        // The reviser's question is due and assumed on the feature: nothing waits on it any more, so nothing is told.
      ]);
      expect(lines[0].people).toEqual(["android-reviewer", "sample-developer"]);
      expect(api.inboxNotify(session.root, DUE).events).toEqual([]);
      // Later, the brief parks: one new event.
      expect(api.inboxNotify(session.root, PARKED).events.map((e) => e["event"])).toEqual(["parked"]);
      expect(existsSync(planted)).toBe(false);
    } finally {
      saveSettings(before);
    }
  });
});
