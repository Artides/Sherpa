import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { VERBS, answer } from "../src/cli/probe.js";
import { EXAMPLE } from "./support/stand-in.js";

// S7-R0-06: the probe answers every verb, one JSON line per request.
const REPO = resolve(import.meta.dirname, "..");
const ask = (request: object) => JSON.parse(answer(JSON.stringify({ id: 1, ...request })));
const ok = (request: object) => {
  const out = ask(request);
  expect(out.ok, JSON.stringify(out)).toBe(true);
  return out.result;
};

describe("the probe (S7-R0-06)", () => {
  it("answers each verb", () => {
    expect(ok({ verb: "yaml.parse", text: "a: 1\nb: [x]\n" })).toEqual({ data: { a: 1, b: ["x"] }, diagnostics: [] });
    expect(ok({ verb: "yaml.parse", text: "a: 1\na: 2\n" }).diagnostics[0].ruleId).toBe("yaml/duplicate-key");
    expect(ok({ verb: "yaml.stringify", value: { b: [1, 2], a: "x" } })).toBe("b:\n  - 1\n  - 2\na: x\n");
    expect(ok({ verb: "yaml.document.set", text: "# keep\na: 1\n", path: ["b"], value: 2 })).toBe("# keep\na: 1\nb: 2\n");
    expect(ok({ verb: "yaml.document.delete", text: "a: 1\nb: 2\n", path: ["a"] })).toBe("b: 2\n");
    expect(ok({ verb: "json.canonical", value: { b: 1, a: [2, { d: 1, c: 0 }] } })).toBe('{"a":[2,{"c":0,"d":1}],"b":1}');
    expect(ok({ verb: "hash", value: { a: 1 } })).toMatch(/^sha256:[0-9a-f]{64}$/);
    expect(ok({ verb: "hash", text: "abc" })).toBe("sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    expect(ok({ verb: "cel.check", expr: "n + 1", scope: { n: "int" } })).toEqual({ ok: true, type: "int" });
    expect(ok({ verb: "cel.eval", expr: "n + 1", scope: { n: "int" }, values: { n: 2 } })).toBe(3);
    const text = readFileSync(join(EXAMPLE, ".sherpa/ir/notes.domain.yaml"), "utf8");
    expect(ok({ verb: "schema.validate", text, schema: "ir/domain.schema.json" })).toEqual([]);
    expect(ok({ verb: "ir.check", root: EXAMPLE }).ok).toBe(true);
    expect(ok({ verb: "link", root: EXAMPLE, ir: "notes.feature" })).toEqual([]);
    const runs = ok({ verb: "interpreter.run", root: EXAMPLE, ir: "notes.feature" });
    expect(runs.length).toBe(12);
    expect(runs.every((r: { ok: boolean }) => r.ok)).toBe(true);
    expect(ok({ verb: "walks", root: EXAMPLE, ir: "notes.feature" }).length).toBeGreaterThan(0);
    expect(ok({ verb: "mutants", root: EXAMPLE, ir: "notes.feature" }).length).toBeGreaterThan(0);
    expect(ok({ verb: "cel.check", root: EXAMPLE, ir: "notes.feature", expr: "n.title", scope: { n: "domain.Note" } })).toEqual({ ok: true, type: "string" });
    expect(ok({ verb: "template.render", source: "Hello {{name}}", data: { name: "notes" } })).toBe("Hello notes");
    const units = ok({ verb: "plan.units", root: EXAMPLE, target: "ios" });
    expect(units.length).toBeGreaterThan(10);
    expect(units[0]).toEqual(expect.objectContaining({ id: expect.any(String), key: expect.stringMatching(/^sha256:/) }));
    expect(ok({ verb: "diff.unified", path: "a.txt", before: "a\nb\n", after: "a\nc\n" })).toBe("--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,2 @@\n a\n+c\n-b\n");
    expect(ok({ verb: "redact.leaks", texts: ["key sk-ant-api03-" + "x".repeat(90)] })).toEqual([{ kind: "api-key", text: 0, offset: 4 }]);
    expect(Array.isArray(ok({ verb: "packet.lint", text: "A plain sentence.", ids: [] }))).toBe(true);
    expect(ok({ verb: "tokens.estimate", texts: ["abcd", "ef"] })).toBe(2);
    expect(ok({ verb: "settings.resolve", root: EXAMPLE, target: "ios", field: "libraryForm" })).toEqual({ value: "spm", source: "the pack's default" });
  });

  it("covers every verb of the plan, and refuses an unknown one in the engine's words", () => {
    expect(Object.keys(VERBS).sort()).toEqual(
      ["yaml.parse", "yaml.stringify", "yaml.document.set", "yaml.document.delete", "json.canonical", "hash", "cel.check", "cel.eval", "schema.validate", "ir.check", "link", "interpreter.run", "walks", "mutants", "template.render", "plan.units", "diff.unified", "redact.leaks", "packet.lint", "tokens.estimate", "settings.resolve"].sort(),
    );
    expect(ask({ verb: "nope" })).toEqual({ id: 1, ok: false, error: "the probe has no verb nope" });
    expect(ask({ verb: "cel.check", expr: "x", scope: {} }).result).toEqual({ ok: false, message: "the name x is not in scope" });
    expect(JSON.parse(answer("{not json"))).toEqual({ id: null, ok: false, error: "the text is not valid JSON" });
  });

  it("runs as a hidden command over stdin, and says how fast", () => {
    const requests = Array.from({ length: 2000 }, (_, i) => JSON.stringify({ id: i, verb: "cel.eval", expr: "n * 2 + 1", scope: { n: "int" }, values: { n: i } })).join("\n");
    const started = performance.now();
    const run = spawnSync(process.execPath, [join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "src", "cli", "main.ts"), "__probe"], { input: requests, encoding: "utf8" });
    const ms = performance.now() - started;
    const lines = run.stdout.trim().split("\n").map((l) => JSON.parse(l));
    expect(lines.length).toBe(2000);
    expect(lines[1999]).toEqual({ id: 1999, ok: true, result: 3999 });
    console.log(`[S7-R0-06] the probe answered 2000 cel.eval requests in ${Math.round(ms)} ms, start included (${Math.round(2000 / (ms / 1000))} a second)`);
    expect(run.status).toBe(0);
  }, 120_000);
});
