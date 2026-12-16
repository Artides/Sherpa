import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// S7-R0-13 (N3): the engine reads the time of day only through its clock (src/core/clock.ts), so --now and the Rust engine's
// injected clock govern every date it writes. A duration is measured with performance.now() and is never a date.
const files = (dir: string): string[] => readdirSync(dir).flatMap((n) => (statSync(join(dir, n)).isDirectory() ? files(join(dir, n)) : n.endsWith(".ts") ? [join(dir, n)] : []));

describe("determinism inventory (S7-R0-13)", () => {
  it("reads the real clock only in the engine's clock", () => {
    const reads = files("src").flatMap((f) =>
      readFileSync(f, "utf8")
        .split("\n")
        .map((line, i) => [f, i + 1, line] as const)
        .filter(([, , line]) => /\bnew Date\(\)|\bDate\.now\(\)/.test(line) && !line.trim().startsWith("*") && !line.trim().startsWith("//")),
    );
    expect(reads.filter(([f]) => f !== join("src", "core", "clock.ts")).map(([f, n]) => `${f}:${n}`)).toEqual([]);
  });

  it("names every module-level mutable that a result can depend on, with its scope", () => {
    // The Rust engine keeps the same scope for each, or a BUG-nn entry records the difference (plan §5.4, R0-13).
    const INVENTORY: Record<string, string> = {
      "src/core/model/redact.ts": "KNOWN: the secrets read in this process, redacted from every text after; per process",
      "src/core/prompts.ts": "cache: prompt files read once; per process (a server keeps a prompt it read until it restarts)",
      "src/core/hand/record.ts": "cache and verified: hand records by file stamp, signature checks by content; per process",
      "src/core/signing.ts": "verified: signature checks by content; per process",
      "src/core/ir/validate.ts": "compiled and ajv: compiled schemas; per process",
      "src/core/settings.ts": "allowEnv: --allow-env of this run; per process",
      "src/core/lock.ts": "held: the project locks this process holds; per process",
      "src/core/clock.ts": "offset: --now; per process",
      "src/core/random.ts": "state: SHERPA_SEED's generator; per process",
      "src/core/generate/scripted-tools.ts": "root and loaded: SHERPA_TOOLS's file and the answers used; per process",
      "src/core/swap.ts": "fault: a test's injected failure; per process, tests only",
      "src/core/store.ts": "beforeRename: a test's hook; per process, tests only",
      "src/cli/probe.ts": "workspaces: the probe's loaded projects; per probe process",
    };
    const mutable = files("src").filter((f) => /^(let \w+|const \w+ = new (Map|Set)(<[^>]*>)?\(\);?$)/m.test(readFileSync(f, "utf8")));
    expect(mutable.filter((f) => !INVENTORY[f]).sort()).toEqual([]);
  });
});
