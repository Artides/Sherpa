import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { engineCommand, engineShell } from "../src/core/engine.js";

// S7-R0-11 (0190): {sherpa} is the running engine's own command line.
describe("the engine's own path (S7-R0-11)", () => {
  it("is the Node program, its options and the script, in that order", () => {
    const words = engineCommand();
    expect(words[0]).toBe(process.execPath);
    expect(words.slice(1, -1)).toEqual(process.execArgv);
    expect(words.at(-1)).toBe(process.argv[1]);
    expect(engineShell()).toBe(words.map((w) => `"${w}"`).join(" "));
  });

  it("is what the hook runs when no sherpa is on PATH", () => {
    const repo = mkdtempSync(join(tmpdir(), "sherpa-hook-"));
    execFileSync("git", ["init", "-q"], { cwd: repo });
    const project = join(repo, "app");
    mkdirSync(project);
    const { path } = api.hookInstall(project);
    const hook = readFileSync(path, "utf8");
    expect(hook).toContain('if command -v sherpa >/dev/null 2>&1; then\n  exec sherpa drift --root "app"\nfi\n');
    expect(hook).toContain(`exec ${engineShell()} drift --root "app"\n`);
  });
});
