import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { next, setSeed, tempFolder } from "../src/core/random.js";

// S7-R0-04 (0190): with SHERPA_SEED every random value is drawn from SplitMix64, which the Rust engine reproduces bit for bit.
describe("seeded randomness (S7-R0-04)", () => {
  afterEach(() => setSeed(undefined));

  it("is SplitMix64: the reference values of seed 1234567, and the first of seed 0", () => {
    setSeed("1234567");
    expect([next(), next(), next()].map(String)).toEqual(["6457827717110365317", "3203168211198807973", "9817491932198370423"]);
    setSeed("0");
    expect([next(), next(), next()].map((v) => v.toString(16).padStart(16, "0"))).toEqual(["e220a8397b1dcdaf", "6e789e6aa1b965f4", "06c45d188009454f"]);
  });

  it("names temporary folders the same under one seed and differently under another", () => {
    const base = mkdtempSync(join(tmpdir(), "sherpa-seed-"));
    const names = (seed: string) => {
      setSeed(seed);
      const made = [0, 1, 2].map(() => tempFolder(join(base, `run${seed}-`)));
      for (const m of made) {
        expect(existsSync(m)).toBe(true);
        rmSync(m, { recursive: true });
      }
      return made.map((m) => basename(m).replace(`run${seed}-`, ""));
    };
    const one = names("7");
    expect(names("7")).toEqual(one);
    expect(names("8")).not.toEqual(one);
    expect(one.every((n) => /^[0-9a-z]{6}$/.test(n))).toBe(true);
    setSeed(undefined);
    expect(basename(tempFolder(join(base, "free-")))).toMatch(/^free-.{6}$/);
  });

  it("refuses a seed that is not a whole number", () => {
    expect(() => setSeed("abc")).toThrow(/whole number/);
  });
});
