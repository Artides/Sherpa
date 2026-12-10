import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import { validateIrFile, validateIrText } from "../src/core/ir/validate.js";

const IR = join(__dirname, "..", "examples", "notes", ".sherpa", "ir");
const files = {
  domain: join(IR, "notes.domain.yaml"),
  feature: join(IR, "notes.feature.yaml"),
  port: join(IR, "note-store.port.yaml"),
  composition: join(IR, "app.composition.yaml"),
};

type Doc = Record<string, any>;

/** The sample IR of a kind, changed by `edit`, checked again. */
function broken(kind: keyof typeof files, edit: (doc: Doc) => void) {
  const doc = parse(readFileSync(files[kind], "utf8")) as Doc;
  edit(doc);
  return validateIrText(stringify(doc), `${kind}.yaml`);
}

describe("the sample IRs", () => {
  for (const [kind, file] of Object.entries(files)) {
    it(`${kind} is valid`, () => {
      expect(validateIrFile(file)).toEqual([]);
    });
  }
});

describe("the schema refuses", () => {
  it("a kind it does not know", () => {
    const found = broken("domain", (d) => (d.kind = "screen"));
    expect(found.map((f) => f.ruleId)).toEqual(["schema/kind"]);
  });

  it("an element without a title", () => {
    const found = broken("domain", (d) => delete d.stateMachines[0].states[0].title);
    expect(found.some((f) => f.ruleId === "schema/required" && f.message.includes('"title"'))).toBe(true);
  });

  it("a description of more than one line", () => {
    const found = broken("domain", (d) => (d.types[1].description = "one\ntwo"));
    expect(found.some((f) => f.ruleId === "schema/pattern")).toBe(true);
  });

  it("a top-level element without an origin", () => {
    const found = broken("feature", (d) => delete d.useCases[0].origin);
    expect(found.some((f) => f.message.includes('"origin"'))).toBe(true);
  });

  it("an inference without premises", () => {
    const found = broken("port", (d) => (d.stateMachine.origin = { type: "inference" }));
    expect(found.some((f) => f.message.includes('"premises"'))).toBe(true);
  });

  it("an origin without a reference", () => {
    const found = broken("domain", (d) => (d.types[0].origin = { type: "decision" }));
    expect(found.some((f) => f.message.includes('"ref"'))).toBe(true);
  });

  it("a property the schema does not know", () => {
    const found = broken("feature", (d) => (d.screens[0].layout = { padding: 16 }));
    expect(found.some((f) => f.ruleId === "schema/unevaluatedProperties" && f.message.includes('"layout"'))).toBe(true);
  });

  it("an action that sends no event", () => {
    const found = broken("feature", (d) => delete d.screens[0].view.nodes.at(-1).send);
    expect(found.some((f) => f.message.includes('"send"'))).toBe(true);
  });

  it("a step that does two things", () => {
    const found = broken("feature", (d) => (d.useCases[0].steps[0].return = "stored"));
    expect(found.some((f) => f.ruleId === "schema/oneOf")).toBe(true);
  });

  it("a feature error without an outcome for the user", () => {
    const found = broken("feature", (d) => delete d.errors[0].outcome);
    expect(found.some((f) => f.message.includes('"outcome"'))).toBe(true);
  });

  it("a non-functional requirement without a measurable criterion", () => {
    const found = broken("feature", (d) => delete d.nonFunctional[0].criterion);
    expect(found.some((f) => f.message.includes('"criterion"'))).toBe(true);
  });

  it("a port without an owner", () => {
    const found = broken("port", (d) => delete d.owner);
    expect(found.some((f) => f.message.includes('"owner"'))).toBe(true);
  });

  it("a port without an approval request", () => {
    const found = broken("port", (d) => delete d.approval);
    expect(found.some((f) => f.message.includes('"approval"'))).toBe(true);
  });

  it("a ladder entry that does not say why the higher rungs failed", () => {
    const found = broken("port", (d) => (d.ladder[0].rejected = []));
    expect(found.some((f) => f.ruleId === "schema/minItems")).toBe(true);
  });

  it("a composition with no entry", () => {
    const found = broken("composition", (d) => delete d.entry);
    expect(found.some((f) => f.message.includes('"entry"'))).toBe(true);
  });

  it("an enum with fields", () => {
    const found = broken("domain", (d) => (d.types[0].fields = [{ id: "x", type: "string", title: "X", description: "x" }]));
    expect(found.length).toBeGreaterThan(0);
  });
});

describe("a finding", () => {
  it("carries the place of the fault", () => {
    const text = readFileSync(files.domain, "utf8").replace("kind: entity", "kind: aggregate");
    const found = validateIrText(text, "notes.domain.yaml");
    const line = text.split("\n").findIndex((l) => l.includes("kind: aggregate"));
    const hit = found.find((f) => f.ruleId === "schema/enum");
    expect(hit?.range.start.line).toBe(line);
    expect(hit?.severity).toBe("error");
    expect(hit?.file).toBe("notes.domain.yaml");
  });

  it("reports YAML that does not parse", () => {
    const found = validateIrText("kind: domain\n  id: [", "bad.yaml");
    expect(found.length).toBeGreaterThan(0);
    expect(found.every((f) => f.ruleId.startsWith("yaml/"))).toBe(true);
  });

  it("reports a key written twice", () => {
    const found = validateIrText("kind: domain\nkind: feature\n", "twice.yaml");
    expect(found[0]?.ruleId).toBe("yaml/duplicate-key");
  });
});
