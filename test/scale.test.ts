import { afterEach, describe, expect, it, vi } from "vitest";
import * as api from "../src/core/api.js";
import { Workspace } from "../src/core/workspace.js";
import { manyFeatures } from "./support/many.js";

const NOW = new Date("2026-12-14T12:00:00Z");

/** How many times `read` loads the project. */
function loadsOf(read: () => unknown): number {
  const spy = vi.spyOn(Workspace, "load");
  try {
    read();
    return spy.mock.calls.length;
  } finally {
    spy.mockRestore();
  }
}

describe("a read loads the project once, whatever its size (S0-07, S-1)", () => {
  afterEach(() => vi.restoreAllMocks());

  it("status and workspace.state load it once on the sample and on 25 more features, and answer on the sample as before", () => {
    const sample = manyFeatures(0);
    expect(loadsOf(() => api.status(sample))).toBe(1);
    expect(loadsOf(() => api.workspaceState(sample, NOW))).toBe(1);
    // The sample's status as it was before S0-07 (identical bytes, checked when the change was made).
    expect(api.status(sample)).toMatchSnapshot();

    const large = manyFeatures(25);
    const started = performance.now();
    expect(loadsOf(() => api.status(large))).toBe(1);
    expect(loadsOf(() => api.workspaceState(large, NOW))).toBe(1);
    // Generous, for a loaded CI machine: before, these two took 16.5 s each at +25 on the audit's machine.
    expect(performance.now() - started).toBeLessThan(30_000);
    expect((api.status(large) as { irs: unknown[] }).irs).toHaveLength(29);
  }, 120_000);
});
