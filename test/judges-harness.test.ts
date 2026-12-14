import { existsSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ScriptedProvider } from "../src/core/model/scripted.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { heldOutTally, readCase, writeCase, type JudgeCase } from "../scripts/judges-lib.js";
import { sampleCopy } from "./support/stand-in.js";

/** The least answer a JSON Schema allows: every required field, the first of an enum, empty arrays. */
function least(schema: any): unknown {
  if (schema.enum) return schema.enum[0];
  if (schema.type === "object") return Object.fromEntries((schema.required ?? []).map((k: string) => [k, least(schema.properties[k])]));
  if (schema.type === "array") return [];
  if (schema.type === "boolean") return true;
  if (schema.type === "integer" || schema.type === "number") return 0;
  return "";
}

/**
 * The verifier says that TR-2 is broken twice on one element (the second is merged into the first) and once with no quote
 * (discarded for empty evidence); every other call gets the least answer its schema allows.
 */
function provider(): ScriptedProvider {
  return new ScriptedProvider([], (call: ProviderCall) => {
    if (call.label.startsWith("g2.rule:") && call.label.endsWith(":TR-2")) {
      const breaks = (quote: string) => ({ element: "loadFails", verdict: "breaks", quote, reason: "no way forward" });
      return { label: call.label, output: { subjects: [breaks("loadFails"), breaks("again loadFails"), { ...breaks(""), element: "saveFails" }] } };
    }
    return { label: call.label, output: least((call.output as { schema: object }).schema) };
  });
}

const CASES: JudgeCase[] = [
  { id: "tuning-one", file: ".sherpa/ir/notes.domain.yaml", edits: [], expected: ["loadFails"], set: "tuning" },
  { id: "held-one", file: ".sherpa/ir/notes.domain.yaml", edits: [], expected: ["loadFails"], set: "held-out" },
];

describe("the judges' harness keeps every flag (S0-03, J-0, J-7)", () => {
  it("records each flag with what settle did and why it did not block, each call's answer and the cost by judge; a held-out case writes no file", async () => {
    const base = sampleCopy();
    const out = mkdtempSync(join(tmpdir(), "sherpa-judges-"));
    const tuning = await readCase(base, CASES[0]!, 0, { provider: provider(), layered: true });
    const held = await readCase(base, CASES[1]!, 0, { provider: provider() });

    const rule = tuning.flags.filter((f) => f.id.startsWith("g2.rule:TR-2:"));
    expect(rule.map((f) => [f.id, f.outcome, f.into ?? null])).toEqual([
      ["g2.rule:TR-2:loadFails", "kept", null],
      ["g2.rule:TR-2:loadFails", "merged", "g2.rule:TR-2:loadFails"],
      ["g2.rule:TR-2:saveFails", "discarded-empty-evidence", null],
    ]);
    expect(rule[0]).toMatchObject({ judge: "verifier", check: "g2.rule", layer: "verifier", blocks: true, evidence: { kind: "quote", quote: "loadFails" } });
    // loadFails is an element of the feature, not of the domain under review: advice, and the record says why.
    expect(rule[0]).toMatchObject({ verified: false, severity: "advisory", advisoryWhy: "element-not-own" });
    expect(tuning.findings.find((f) => f.id === "g2.rule:TR-2:loadFails")).toMatchObject({ judge: "verifier", merged: 1 });
    expect(tuning.judges).toEqual(["verifier", "probe"]);
    expect(tuning.sampling["verifier"]).toEqual({ samples: 1, aggregate: "any" });
    expect(tuning.calls.some((c) => c.judge === "probe" && c.answer !== undefined)).toBe(true);
    expect(tuning.calls.find((c) => c.label.endsWith(":TR-2"))).toMatchObject({ role: "verifier", judge: "verifier", cached: false });
    expect(Object.keys(tuning.costByJudge).sort()).toEqual(["probe", "verifier"]);
    expect(tuning.layered?.layers[0]?.judge).toBe("verifier");

    expect(writeCase(join(out, "run"), CASES[0]!, [tuning])).toBe(join(out, "run", "tuning-one.json"));
    expect(JSON.parse(readFileSync(join(out, "run", "tuning-one.json"), "utf8")).readings[0].flags.length).toBe(tuning.flags.length);
    expect(writeCase(join(out, "run"), CASES[1]!, [held])).toBeUndefined();
    expect(existsSync(join(out, "run", "held-one.json"))).toBe(false);
    const tally = heldOutTally([tuning, held]);
    expect(tally).toMatchObject({ cases: 1, readings: 1, errors: 0 });
    expect(JSON.stringify(tally)).not.toContain("held-one");
    expect(JSON.stringify(tally)).not.toContain("loadFails");
  }, 120_000);
});
