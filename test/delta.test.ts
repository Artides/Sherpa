import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import { loadBrief } from "../src/core/spec/brief.js";
import { chainTurns, mergeBrief, startDelta } from "../src/core/spec/delta.js";
import { addTurn } from "../src/core/spec/interview.js";
import { BRIEF } from "./support/notes.js";
import * as api from "../src/core/api.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { briefed, dataOf, sampleCopy, standIn } from "./support/stand-in.js";

/**
 * The incremental interview (0172), by program: the transcript chain numbered on, the merge that keeps every old statement
 * as it was, and the brief's checks on the chain. The flow from the new request to G4 is in change.test.ts.
 */

const NEW = { path: ".sherpa/briefs/notes.2.interview.yaml", hash: `sha256:${"0".repeat(64)}` };
const lastR = () => Math.max(...BRIEF.expectedResult.map((s) => Number(s.id.slice(2))));

describe("the merge of a brief (brief-merge-stable)", () => {
  const old = { sherpa: "0.1", kind: "brief", id: "notes", interview: { path: ".sherpa/briefs/notes.interview.yaml", hash: NEW.hash }, ...BRIEF } as Record<string, any>;
  const turns = new Set([18, 19, 20]);
  const empty = { terms: [], expectedResult: [], guardrails: [], outOfScope: [], nonFunctional: [], openQuestions: [] };

  it("adds what is new at the end of its section, with the next ID, and keeps every other statement byte for byte", () => {
    const next = `R-${lastR() + 1}`;
    const merged = mergeBrief(old, { ...empty, expectedResult: [{ id: next, statement: "The user tags a note with one word.", turns: [19] }], terms: [{ term: "tag", definition: "One word a user puts on a note.", turns: [19] }] }, NEW, turns);
    expect(merged.problems).toEqual([]);
    expect(merged.added).toEqual([next]);
    const at = (data: any, section: string) => stringify(data[section]);
    for (const section of ["guardrails", "outOfScope", "nonFunctional", "openQuestions"]) expect(at(merged.data, section)).toBe(at(old, section));
    expect(stringify(merged.data["expectedResult"].slice(0, -1))).toBe(stringify(old["expectedResult"]));
    expect(merged.data["expectedResult"].at(-1)).toEqual({ id: next, statement: "The user tags a note with one word.", turns: [19], interview: "notes.2" });
    expect(merged.data["domain"].terms.at(-1)).toMatchObject({ term: "tag", interview: "notes.2" });
    expect(merged.data["interviews"]).toEqual([NEW]);
    // The old brief is not touched: the merge works on a copy.
    expect(old["interviews"]).toBeUndefined();
  });

  it("replaces a changed statement in place, and refuses an ID that does not continue, a turn of another interview, or nothing", () => {
    const changed = mergeBrief(old, { ...empty, expectedResult: [{ id: "R-2", statement: "The user adds a note, with a tag or none.", turns: [20] }] }, NEW, turns);
    expect(changed.problems).toEqual([]);
    expect(changed.changed).toEqual(["R-2"]);
    expect(changed.data["expectedResult"][1]).toMatchObject({ id: "R-2", interview: "notes.2" });
    expect(stringify(changed.data["expectedResult"][0])).toBe(stringify(old["expectedResult"][0]));
    expect(mergeBrief(old, { ...empty, expectedResult: [{ id: `R-${lastR() + 5}`, statement: "x", turns: [19] }] }, NEW, turns).problems[0]).toMatch(/does not continue the IDs of expectedResult: the next is R-/);
    expect(mergeBrief(old, { ...empty, expectedResult: [{ id: `R-${lastR() + 1}`, statement: "x", turns: [3] }] }, NEW, turns).problems[0]).toMatch(/turns 3, which are not of the new transcript notes\.2/);
    expect(mergeBrief(old, empty, NEW, turns).problems).toEqual(["the brief writer added nothing for the new request"]);
  });
});

describe("the transcript chain (interview-delta)", () => {
  it("numbers the new transcript on from the last turn, and the brief's checks read every transcript of the chain", async () => {
    const s = await briefed();
    const first = loadBrief(s.root, "notes")!;
    const last = Math.max(...first.turns.map((t) => t["n"] as number));
    const id = startDelta(s.root, "notes", "People want to tag their notes.");
    expect(id).toBe("notes.2");
    const transcript = parse(readFileSync(join(s.root, ".sherpa/briefs/notes.2.interview.yaml"), "utf8"));
    expect(transcript).toMatchObject({ id: "notes.2", from: last + 1, turns: [{ n: last + 1, by: "developer" }] });
    addTurn(s.root, id, "interviewer", "Is a tag one word?");
    addTurn(s.root, id, "developer", "Yes, one word.");
    // The brief with the chain: a statement of the new transcript cites its turns; the checks see them.
    const path = join(s.root, ".sherpa/briefs/notes.brief.yaml");
    const data = parse(readFileSync(path, "utf8"));
    const { sha256 } = await import("../src/core/util.js");
    const merged = mergeBrief(data, { terms: [], expectedResult: [{ id: `R-${lastR() + 1}`, statement: "The user tags a note with one word.", turns: [last + 3] }], guardrails: [], outOfScope: [], nonFunctional: [], openQuestions: [] }, { path: ".sherpa/briefs/notes.2.interview.yaml", hash: sha256(readFileSync(join(s.root, ".sherpa/briefs/notes.2.interview.yaml"))) }, new Set([last + 1, last + 2, last + 3]));
    writeFileSync(path, stringify(merged.data, { lineWidth: 0 }));
    const brief = loadBrief(s.root, "notes")!;
    expect(brief.diagnostics).toEqual([]);
    expect(brief.turns.length).toBe(first.turns.length + 3);
    expect(chainTurns(s.root, brief.data).map((t) => t["n"])).toEqual(brief.turns.map((t) => t["n"]));
    // A transcript of the chain that changed since is refused, as the first one is.
    addTurn(s.root, id, "developer", "And colours, later.");
    expect(loadBrief(s.root, "notes")!.diagnostics.map((d) => d.ruleId)).toContain("brief/interview-hash");
  });
});

describe("G0's three cases of the incremental interview, scored by program", () => {
  const developer = (call: ProviderCall) => [...dataOf(call).map((d) => d.text).join("\n").matchAll(/^\[(\d+)\] developer:/gm)].map((m) => Number(m[1]));
  const careful = (call: ProviderCall) => {
    if (call.label.startsWith("interview.delta.turn:")) {
      const asked = (dataOf(call).at(-1)!.text.match(/\] interviewer:/g) ?? []).length;
      return { label: call.label, output: asked === 0 ? { done: false, question: "Which notes may be pinned, and how many at once?", options: [], default: "" } : { done: true, question: "" } };
    }
    if (call.label.startsWith("ir.write.delta:")) return { label: call.label, output: { files: [], edits: [{ ir: "notes.feature", operations: [{ op: "replace", at: "description", yaml: "'Notes: list, add, change, archive, pin.'" }] }] } };
    if (call.label.startsWith("interview.delta.brief:")) {
      const brief = parse(dataOf(call)[0]!.text);
      const next = Math.max(...brief.expectedResult.map((x: any) => Number(x.id.slice(2)))) + 1;
      return { label: call.label, output: { terms: [], expectedResult: [{ id: `R-${next}`, statement: "The user pins up to three saved notes; pinned notes come first in the list.", turns: developer(call) }], guardrails: [], outOfScope: [], nonFunctional: [], openQuestions: [] } };
    }
    return undefined;
  };

  it("measures the interviewer and the merge; the case files are the engine's", async () => {
    const root = sampleCopy();
    const session: api.Session = { root, provider: standIn(root, careful) };
    const result = (await api.evalRun(session, { cases: ["notes-interview-delta", "notes-brief-merge-stable", "notes-ir-propose-beside-frozen"] })) as any;
    const byId = (id: string) => result.cases.find((c: any) => c.id === id);
    const [interview, merge] = [byId("notes-interview-delta"), byId("notes-brief-merge-stable")];
    // The writer only edited a frozen feature: a new version beside it, which passes the checks; but no new file of its own.
    expect(byId("notes-ir-propose-beside-frozen")).toMatchObject({ written: { ok: true, files: [], edited: [".sherpa/ir/notes.feature.yaml"] }, metrics: { beside: 0, loads: 1 } });
    expect(interview).toMatchObject({ id: "notes-interview-delta", kind: "delta", failed: [], questions: 1, metrics: { stops: 1, notSettled: 1 } });
    expect(merge).toMatchObject({ id: "notes-brief-merge-stable", failed: [], metrics: { stable: 1, continues: 1, cites: 1 } });
  });

  it("fails an interviewer that asks again what the brief settles, and a writer that renumbers", async () => {
    const root = sampleCopy();
    const asking = (call: ProviderCall) => {
      if (call.label.startsWith("interview.delta.turn:")) {
        const asked = (dataOf(call).at(-1)!.text.match(/\] interviewer:/g) ?? []).length;
        return { label: call.label, output: asked < 6 ? { done: false, question: "Where are notes kept, and what happens when a save fails?", options: [], default: "" } : { done: true, question: "" } };
      }
      if (call.label.startsWith("interview.delta.brief:")) return { label: call.label, output: { terms: [], expectedResult: [{ id: "R-1", statement: "The user pins notes.", turns: [1] }], guardrails: [], outOfScope: [], nonFunctional: [], openQuestions: [] } };
      return undefined;
    };
    const result = (await api.evalRun({ root, provider: standIn(root, asking) }, { cases: ["notes-interview-delta", "notes-brief-merge-stable"] })) as any;
    const byId = (id: string) => result.cases.find((c: any) => c.id === id);
    const [interview, merge] = [byId("notes-interview-delta"), byId("notes-brief-merge-stable")];
    expect(interview.metrics).toMatchObject({ stops: 0, notSettled: 0.5 });
    expect(merge.metrics).toMatchObject({ stable: 0, continues: 0 });
    expect(merge.refused.join(" ")).toMatch(/turns 1, which are not of the new transcript/);
  });
});
