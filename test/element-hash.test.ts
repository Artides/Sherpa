import { describe, expect, it } from "vitest";
import { elementHashOf } from "../src/core/gates/g2.js";

/** A feature whose scenario `cancel` has the same local ID as a step of another scenario (S0-11, J-21). */
const feature = (stepText: string, scenarioText: string) => ({
  id: "notes.feature",
  scenarios: [
    { id: "save", steps: [{ id: "open", do: "open the editor" }, { id: "cancel", do: stepText }] },
    { id: "cancel", given: scenarioText, steps: [{ id: "open", do: "open the editor" }] },
  ],
});

describe("elementHashOf keys by path (S0-11, J-21)", () => {
  it("a step and a scenario sharing a local ID have distinct hashes", () => {
    const hash = elementHashOf(feature("press cancel", "an open editor"));
    expect(hash("cancel")).toBeDefined();
    expect(hash("save.cancel")).toBeDefined();
    expect(hash("cancel")).not.toBe(hash("save.cancel"));
  });

  it("an edit of the step leaves the scenario's hash, and a decision on it, as they were", () => {
    const before = elementHashOf(feature("press cancel", "an open editor"));
    const after = elementHashOf(feature("press the cancel button", "an open editor"));
    expect(after("cancel")).toBe(before("cancel"));
    expect(after("save.cancel")).not.toBe(before("save.cancel"));
  });

  it("a name nothing has gives no hash", () => {
    const hash = elementHashOf(feature("press cancel", "an open editor"));
    expect(hash("nowhere")).toBeUndefined();
    expect(hash("save.nowhere")).toBeUndefined();
  });
});
