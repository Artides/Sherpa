import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { irCheck } from "../src/core/api.js";
import { loadCases } from "../src/core/eval/run.js";
import { elementIds } from "../src/core/ir/provenance.js";
import { ENGINE_ROOT } from "../src/core/ir/validate.js";
import type { Obj } from "../src/core/util.js";
import { Workspace } from "../src/core/workspace.js";
import { asDraft } from "../scripts/judges-lib.js";

/**
 * The high-risk reviewer's G0 cases measure the reviewer (S0-06, J-5): no deterministic check sees their defect. Each case's
 * edits are applied as G0 applies them, the edited files become drafts of a new major version (what G2 reviews), and
 * `ir check` must find nothing. The label a case expects names an element of the file under review.
 */
const RISK = loadCases(ENGINE_ROOT).filter((c) => c["kind"] === "risk");

describe("the reviewer's G0 cases pass layer 1 (S0-06)", () => {
  it("there are the rewritten golden case and at least ten tuning cases", () => {
    expect(RISK.map((c) => c["id"])).toContain("notes-risk-seeded");
    expect(RISK.length).toBeGreaterThanOrEqual(11);
  });

  for (const c of RISK) {
    it(`${c["id"]}: ir check finds nothing, and the expected label names an element of ${c["artifact"]}`, () => {
      // The sample as G0's working copy has it: the frozen files and their frozen copies, no cache and no runs.
      const dir = mkdtempSync(join(tmpdir(), "sherpa-risk-"));
      cpSync(join(ENGINE_ROOT, "examples", "notes"), dir, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs)|\.swiftpm|\.build|build|\.gradle)$/.test(from) });
      const edited = new Set<string>();
      for (const e of c["edits"] as Obj[]) {
        const path = join(dir, e["file"] as string);
        const text = readFileSync(path, "utf8");
        expect(text.split(e["find"] as string).length, `an edit of ${c["id"]} applies once`).toBe(2);
        writeFileSync(path, text.replace(e["find"] as string, () => e["replace"] as string));
        edited.add(e["file"] as string);
      }
      for (const f of edited) writeFileSync(join(dir, f), asDraft(readFileSync(join(dir, f), "utf8")));
      expect(irCheck(dir).diagnostics.map((d) => `${d.ruleId} ${d.file}: ${d.message}`)).toEqual([]);

      const file = Workspace.load(dir).file(c["artifact"] as string)!;
      const ids = elementIds(file);
      const present = (c["labels"] as Obj[]).find((l) => l["expect"] === "present")!;
      const names = /\(([^)]+)\)\$$/.exec(present["match"] as string)![1]!.split("|");
      expect(names.some((n) => ids.has(n)), `${names.join(", ")} against ${[...ids].join(", ")}`).toBe(true);
    });
  }
});
