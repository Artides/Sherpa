import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { IR, edit, rulesOf, sampleCopy } from "./support/stand-in.js";

const FEATURE = IR("notes.feature");
const PORT = IR("note-store.port");

/** Two neutral hooks on the sample: one on a node, one on a moment of a screen. */
export const HOOKS = [
  { id: "saveBounce", title: "Save bounce", description: "The save action springs when it is pressed.", at: { screen: "NoteEdit", node: "save" }, purpose: "animation", reason: "How an action answers a press is each platform's own motion; the IR says only that it is pressed." },
  { id: "listWarmUp", title: "List warm-up", description: "Prepares the rows before the list is shown.", at: { screen: "NoteList", on: "appear" }, purpose: "performance", reason: "Preparing rows ahead is a measure of one platform's renderer; it changes nothing the user can observe." },
];

const featureRules = (root: string) => api.irCheck(root).diagnostics.filter((d) => d.file === FEATURE).map((d) => d.ruleId);

describe("neutral hooks in the IR (M14)", () => {
  it("a feature may declare hooks on a node or on a moment of a screen", () => {
    const root = sampleCopy();
    edit(root, FEATURE, (d) => (d.hooks = HOOKS));
    expect(featureRules(root)).toEqual([]);
  });

  const refused: [string, string, (hooks: any[]) => void][] = [
    ["a platform API in the description of a hook", "l0/platform-name", (h) => (h[0].description = "The save action springs with a UIKit spring animation.")],
    ["a platform name in the reason of a hook", "l0/platform-name", (h) => (h[1].reason = "Jetpack Compose prepares rows lazily.")],
    ["a platform name inside the ID of a hook", "l0/platform-name", (h) => (h[0].id = "swiftuiSaveBounce")],
    ["another platform name inside the ID of a hook", "l0/platform-name", (h) => (h[1].id = "composeListWarmUp")],
    ["a hook on a screen the feature does not have", "hook/at", (h) => (h[1].at.screen = "Settings")],
    ["a hook on a node of another screen", "hook/at", (h) => (h[0].at.screen = "NoteList")],
    ["two hooks with one ID", "ids/unique", (h) => (h[1].id = h[0].id)],
    ["an attachment point outside the vocabulary", "schema/enum", (h) => (h[1].at.on = "viewDidLoad")],
  ];
  for (const [name, rule, change] of refused) {
    it(`refuses ${name}: ${rule}`, () => {
      const root = sampleCopy();
      edit(root, FEATURE, (d) => {
        d.hooks = structuredClone(HOOKS);
        change(d.hooks);
      });
      expect(rulesOf(root)).toContain(rule);
    });
  }
});

/** The sample's port made optional: the store answers an empty list and fails a save where no module implements it. */
export function optional(d: any): void {
  d.optional = true;
  d.operations[0].default = { returns: "[]" };
  d.operations[1].default = { fails: "Unavailable" };
  delete d.implementations.android;
}

describe("optional ports: hooks with a contract (M14)", () => {
  it("an optional port needs no module on every target, and its defaults hold the contract", () => {
    const root = sampleCopy();
    edit(root, PORT, optional);
    expect(api.irCheck(root).diagnostics.filter((d) => d.file === PORT).map((d) => d.ruleId)).toEqual([]);
  });

  it("a port that is not optional still needs a module on every target", () => {
    const root = sampleCopy();
    edit(root, PORT, (d) => delete d.implementations.android);
    expect(rulesOf(root)).toContain("port/implementation");
  });

  const refused: [string, (d: any) => void][] = [
    ["an operation with a result and no default", (d) => delete d.operations[0].default],
    ["a default that breaks a postcondition", (d) => (d.operations[0].default = { returns: '[{"id": "n1", "title": "A", "body": "", "status": "draft"}]' })],
    ["a default that reads its input", (d) => (d.operations[1].default = { returns: "note" })],
    ["a default that is no value of the output type", (d) => (d.operations[0].default = { returns: '"nothing"' })],
    ["a default that fails with an error the operation does not declare", (d) => (d.operations[1].default = { fails: "Gone" })],
  ];
  for (const [name, change] of refused) {
    it(`refuses ${name}: port/optional-default`, () => {
      const root = sampleCopy();
      edit(root, PORT, (d) => {
        optional(d);
        change(d);
      });
      expect(rulesOf(root)).toContain("port/optional-default");
    });
  }

  it("has its own risk class (D-15): high only for personal data, concurrency or security", () => {
    const root = sampleCopy();
    edit(root, PORT, (d) => {
      optional(d);
      d.risk = { level: "medium", reasons: ["l4-port"] };
    });
    expect(rulesOf(root)).not.toContain("risk/port");
    edit(root, PORT, (d) => (d.risk = { level: "medium", reasons: ["personal-data"] }));
    expect(rulesOf(root)).toContain("risk/port");
    edit(root, PORT, (d) => {
      delete d.optional;
      d.risk = { level: "medium", reasons: ["l4-port"] };
    });
    expect(rulesOf(root)).toContain("risk/port");
  });
});
