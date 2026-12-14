import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { unifiedDiff } from "../src/core/backport/diff.js";

/** Applies `diff` to a file holding `before` with git, and returns what the file holds after (S0-12, C-16). */
function applied(before: string, diff: string): string {
  const dir = mkdtempSync(join(tmpdir(), "sherpa-diff-"));
  execFileSync("git", ["init", "-q"], { cwd: dir });
  writeFileSync(join(dir, "f.txt"), before);
  writeFileSync(join(dir, "change.diff"), diff);
  execFileSync("git", ["apply", "--check", "change.diff"], { cwd: dir, stdio: "pipe" });
  execFileSync("git", ["apply", "change.diff"], { cwd: dir, stdio: "pipe" });
  return readFileSync(join(dir, "f.txt"), "utf8");
}

const LINES = Array.from({ length: 12 }, (_, i) => `line ${i + 1}`);

describe("unifiedDiff (S0-12)", () => {
  it("an edit within three lines of the end of a file gives a diff git applies", () => {
    const before = `${LINES.join("\n")}\n`;
    const after = before.replace("line 11", "line eleven");
    const diff = unifiedDiff("f.txt", before, after);
    expect(diff).not.toMatch(/^ $/m);
    expect(applied(before, diff)).toBe(after);
  });

  it("a line added at the end, and the last line removed", () => {
    const before = `${LINES.join("\n")}\n`;
    expect(applied(before, unifiedDiff("f.txt", before, `${before}line 13\n`))).toBe(`${before}line 13\n`);
    const shorter = `${LINES.slice(0, -1).join("\n")}\n`;
    expect(applied(before, unifiedDiff("f.txt", before, shorter))).toBe(shorter);
  });

  it("files with no final newline, and a change of the final newline alone", () => {
    const bare = LINES.join("\n");
    const edited = bare.replace("line 12", "line twelve");
    const diff = unifiedDiff("f.txt", bare, edited);
    expect(diff).toContain("\\ No newline at end of file");
    expect(applied(bare, diff)).toBe(edited);
    expect(applied(bare, unifiedDiff("f.txt", bare, `${bare}\n`))).toBe(`${bare}\n`);
    expect(applied(`${bare}\n`, unifiedDiff("f.txt", `${bare}\n`, bare))).toBe(bare);
  });

  it("an edit far from the end gives the same diff as before (added lines first), and the same texts give no diff", () => {
    const before = `${LINES.join("\n")}\n`;
    const after = before.replace("line 2\n", "line two\n");
    expect(unifiedDiff("f.txt", before, after)).toBe("--- a/f.txt\n+++ b/f.txt\n@@ -1,5 +1,5 @@\n line 1\n+line two\n-line 2\n line 3\n line 4\n line 5\n");
    expect(applied(before, unifiedDiff("f.txt", before, after))).toBe(after);
    expect(unifiedDiff("f.txt", before, before)).toBe("");
  });
});
