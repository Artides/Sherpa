import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { takeLock } from "../src/core/lock.js";
import { finishSwaps, setSwapFault, swapIn } from "../src/core/swap.js";

/** A Result's files come into the project in one journaled swap, or not at all (S1-02, 0180). */

function tree(files: Record<string, string>): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-swap-"));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const read = (root: string, path: string): string | undefined => (existsSync(join(root, path)) ? readFileSync(join(root, path), "utf8") : undefined);
const RECORD = ".sherpa/changes/CH-1.yaml";
const BEFORE = { [RECORD]: "status: ready\n", ".sherpa/ir/a.yaml": "version: 1\n", "generated/ios/B.swift": "// b\n", "generated/ios/Gone.swift": "// gone\n", ".sherpa/cache/units/x": "cache" };
const AFTER = { [RECORD]: "status: result\n", ".sherpa/ir/a.yaml": "version: 2\n", "generated/ios/B.swift": "// b\n", "generated/ios/New.swift": "// new\n", ".sherpa/cache/units/x": "other cache" };

function expectAfter(project: string): void {
  expect(read(project, RECORD)).toBe("status: result\n");
  expect(read(project, ".sherpa/ir/a.yaml")).toBe("version: 2\n");
  expect(read(project, "generated/ios/New.swift")).toBe("// new\n");
  expect(read(project, "generated/ios/Gone.swift")).toBeUndefined();
  // The machine's caches are never carried by a swap.
  expect(read(project, ".sherpa/cache/units/x")).toBe("cache");
  expect(existsSync(join(project, ".sherpa/changes/CH-1/apply"))).toBe(false);
}

afterEach(() => setSwapFault());

describe("the swap of a Result (S1-02)", () => {
  it("brings in what changed, takes away what the copy no longer has, never the caches; the change record first", () => {
    const project = tree(BEFORE);
    const copy = tree(AFTER);
    const changed = swapIn(project, copy, "CH-1", [RECORD]);
    expect(changed[0]).toBe(RECORD);
    expect(changed.sort()).toEqual([RECORD, ".sherpa/ir/a.yaml", "generated/ios/Gone.swift", "generated/ios/New.swift"].sort());
    expectAfter(project);
  });

  it("a swap stopped after its journal is finished by the next writer, when it takes the lock", () => {
    const project = tree(BEFORE);
    const copy = tree(AFTER);
    setSwapFault(1);
    expect(() => swapIn(project, copy, "CH-1", [RECORD])).toThrow(/stopped after 1 file/);
    // Part way: the record is in, the IR is not yet.
    expect(read(project, RECORD)).toBe("status: result\n");
    expect(read(project, ".sherpa/ir/a.yaml")).toBe("version: 1\n");
    expect(existsSync(join(project, ".sherpa/changes/CH-1/apply/journal.json"))).toBe(true);
    setSwapFault();
    takeLock(project, "test: the next writer")();
    expectAfter(project);
  });

  it("a swap stopped before its journal leaves the project as it was, and what it copied is taken away", () => {
    const project = tree(BEFORE);
    // What a process left when it died while copying, before the journal.
    mkdirSync(join(project, ".sherpa/changes/CH-1/apply/files/.sherpa/ir"), { recursive: true });
    writeFileSync(join(project, ".sherpa/changes/CH-1/apply/files/.sherpa/ir/a.yaml"), "version: 2\n");
    expect(finishSwaps(project)).toEqual([]);
    expect(existsSync(join(project, ".sherpa/changes/CH-1/apply"))).toBe(false);
    for (const [path, text] of Object.entries(BEFORE)) expect(read(project, path)).toBe(text);
  });
});
