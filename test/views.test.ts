import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import { compareTrees, viewObservationProblems, viewVectors, type ViewEntry, type ViewVectors } from "../src/core/interpreter/views.js";
import { Workspace } from "../src/core/workspace.js";
import { sampleCopy } from "./support/stand-in.js";

function sample(): { ws: Workspace; vectors: ViewVectors } {
  const ws = Workspace.load(sampleCopy());
  return { ws, vectors: viewVectors(ws, ws.file("notes.feature")!) };
}

const stepOf = (vectors: ViewVectors, scenario: string, step: number) => vectors.scenarios.find((s) => s.id === scenario)!.steps.find((s) => s.step === step)!;

/** The lines a pack's view test prints, from a set of trees: what the fake tools print for a faithful view. */
function printed(vectors: ViewVectors, change: (scenario: string, step: number, tree: ViewEntry[]) => ViewEntry[] = (_s, _n, t) => t): string {
  return vectors.scenarios
    .flatMap((s) => s.steps.map((step) => `SHERPA-VIEW ${JSON.stringify({ suite: "notes.feature", scenario: s.id, step: step.step, tree: change(s.id, step.step, structuredClone(step.tree)) })}`))
    .join("\n");
}

describe("the accessibility tree the engine expects (M14)", () => {
  it("is computed from the IR at every step of every scenario: visible nodes in reading order, labels from the catalog, enabled actions", () => {
    const { vectors } = sample();
    const loaded = stepOf(vectors, "listShowsSavedNotes", 1);
    expect(loaded.screen).toBe("NoteList");
    expect(loaded.tree.map((e) => (e.item ? `${e.id}[${e.item}]` : e.id))).toEqual(["noteRows", "openNote[n1]", "archiveRow[n1]", "addNote"]);
    expect(loaded.tree.find((e) => e.id === "openNote")).toMatchObject({ kind: "action", role: "navigation", label: "Milk", enabled: true });
    expect(loaded.tree.find((e) => e.id === "archiveRow")).toMatchObject({ label: "Archive Milk", enabled: true });
    const failed = stepOf(vectors, "loadFailsThenRetry", 1);
    expect(failed.tree).toEqual([
      { id: "loadError", kind: "message", label: "The notes could not be loaded." },
      { id: "retry", kind: "action", role: "primary", label: "Try again", enabled: true },
    ]);
  });

  it("does not change the vectors: the stored oracles keep their bytes", () => {
    const ws = Workspace.load(sampleCopy());
    const feature = ws.file("notes.feature")!;
    const before = JSON.stringify(runScenarios(ws, feature));
    viewVectors(ws, feature);
    expect(JSON.stringify(runScenarios(ws, feature))).toBe(before);
  });

  it("is what the API gives for a feature, and nothing for another kind", () => {
    const root = sampleCopy();
    expect(api.viewVectorsOf(root, "notes.feature").scenarios.length).toBeGreaterThan(5);
    expect(() => api.viewVectorsOf(root, "notes.domain")).toThrow(/only a feature has views/);
  });
});

describe("the view tests find the five seeded defects of the plan, one rule each", () => {
  const { vectors } = sample();
  const at = (scenario: string, step: number) => (s: string, n: number) => s === scenario && n === step;
  const seeded: [string, string, (s: string, n: number, tree: ViewEntry[]) => ViewEntry[]][] = [
    ["a hidden button", "view/hidden", (s, n, t) => (at("listShowsSavedNotes", 1)(s, n) ? t.filter((e) => e.id !== "addNote") : t)],
    ["a wrong label", "view/label", (s, n, t) => (at("listShowsSavedNotes", 1)(s, n) ? t.map((e) => (e.id === "archiveRow" ? { ...e, label: "Delete Milk" } : e)) : t)],
    ["a missing node", "view/missing", (_s, _n, t) => t.filter((e) => e.id !== "retry")],
    ["the wrong order", "view/order", (s, n, t) => (at("listShowsSavedNotes", 1)(s, n) ? [t[3]!, t[0]!, t[1]!, t[2]!] : t)],
    ["a disabled state", "view/enabled", (s, n, t) => (at("listShowsSavedNotes", 1)(s, n) ? t.map((e) => (e.id === "openNote" ? { ...e, enabled: false } : e)) : t)],
  ];
  for (const [name, rule, change] of seeded) {
    it(`${name}: ${rule}`, () => {
      const problems = viewObservationProblems(vectors, printed(vectors, change), "notes.feature");
      expect(problems.map((p) => p.rule)).toContain(rule);
      expect(new Set(problems.map((p) => p.rule))).toEqual(new Set([rule]));
    });
  }

  it("a faithful view gives no problem; a node shown that should not be is view/extra; a step with no line is view/unobserved", () => {
    expect(viewObservationProblems(vectors, printed(vectors), "notes.feature")).toEqual([]);
    const extra = printed(vectors, (s, n, t) => (s === "emptyListSaysSo" && n === 1 ? [...t, { id: "busy", kind: "progress", label: "Loading notes" }] : t));
    expect(viewObservationProblems(vectors, extra, "notes.feature").map((p) => p.rule)).toEqual(["view/extra"]);
    const dropped = printed(vectors).split("\n").slice(1).join("\n");
    expect(viewObservationProblems(vectors, dropped, "notes.feature").map((p) => p.rule)).toEqual(["view/unobserved"]);
  });

  it("compares by node and item, not by the platform's kind or traits", () => {
    const tree: ViewEntry[] = [{ id: "save", kind: "action", role: "primary", label: "Save", enabled: true }];
    expect(compareTrees(tree, [{ id: "save", kind: "button", label: "Save", enabled: true }])).toEqual([]);
  });
});
