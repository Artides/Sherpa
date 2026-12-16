import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import { compareText } from "../src/core/util.js";

// S7-R0-07: every sort a result shows is in code-point order (UTF-8 byte order), the same in the TypeScript oracle and in
// the Rust engine, on every machine and locale.
describe("deterministic order (S7-R0-07)", () => {
  it("orders mixed case, punctuation and non-ASCII keys by code point", () => {
    const keys = ["b", "B", "a-b", "a_b", "a.b", "A", "é", "e", "Z", "ä", "😀", "�", "ab", "a"];
    const sorted = [...keys].sort(compareText);
    expect(sorted).toEqual(["A", "B", "Z", "a", "a-b", "a.b", "a_b", "ab", "b", "e", "ä", "é", "�", "😀"]);
    // Code-point order is UTF-8 byte order.
    const bytes = [...keys].sort((x, y) => Buffer.compare(Buffer.from(x), Buffer.from(y)));
    expect(sorted).toEqual(bytes);
  });

  it("differs from the default UTF-16 sort only above U+FFFF", () => {
    expect(["😀", "�"].sort()).toEqual(["😀", "�"]);
    expect(["😀", "�"].sort(compareText)).toEqual(["�", "😀"]);
  });

  it("leaves no locale collation in the engine", () => {
    const hits = execFileSync("grep", ["-rln", "localeCompare", "src"], { encoding: "utf8" }).split("\n").filter(Boolean);
    expect(hits.filter((f) => !readFileSync(f, "utf8").split("\n").every((l) => !l.includes("localeCompare") || l.trim().startsWith("*")))).toEqual([]);
  });
});
