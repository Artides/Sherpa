import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { frozenSample } from "./support/code-side.js";
import { EXAMPLE, freeze } from "./support/stand-in.js";

// S7-R0-02 and S7-R0-03 (0190): an engine run as a process reaches G3 with no platform tool, answered from a tools file and a
// recording that an in-process test exported from what its stand-ins served.
const REPO = resolve(import.meta.dirname, "..");

function sherpa(root: string, args: string[], env: Record<string, string> = {}) {
  const run = spawnSync(process.execPath, [join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "src", "cli", "main.ts"), ...args, "--root", root], {
    encoding: "utf8",
    env: { ...process.env, SHERPA_RECORDING: "", SHERPA_TOOLS: "", SHERPA_RECORD_SERVED: "", ...env },
    timeout: 600_000,
  });
  return { code: run.status, out: run.stdout, err: run.stderr };
}

describe("tool recordings for a spawned engine (S7-R0-02, S7-R0-03)", () => {
  it("replays G3 through the CLI from the answers an in-process run served, and logs every program it ran", async () => {
    const s = await frozenSample();
    const made = await api.generateRun(s, "ios");
    expect(made.ok).toBe(true);
    // A second copy of the same project, before G3 writes anything to the first.
    const copy = mkdtempSync(join(tmpdir(), "sherpa-oracle-"));
    cpSync(s.root, copy, { recursive: true });

    const served = mkdtempSync(join(tmpdir(), "sherpa-served-"));
    process.env["SHERPA_RECORD_SERVED"] = served;
    let gate: Awaited<ReturnType<typeof api.gateRun>>;
    try {
      gate = await api.gateRun(s, "G3", "notes.feature@ios");
    } finally {
      delete process.env["SHERPA_RECORD_SERVED"];
    }
    expect(gate.status).toBe("pass");
    expect(existsSync(join(served, "tools.yaml"))).toBe(true);
    const tools = parse(readFileSync(join(served, "tools.yaml"), "utf8"));
    expect(tools.answers.length).toBeGreaterThan(0);
    // The files name the project as {root}, so they answer in any copy.
    expect(readFileSync(join(served, "tools.yaml"), "utf8")).not.toContain(s.root);
    if (!existsSync(join(served, "recording.yaml"))) writeFileSync(join(served, "recording.yaml"), "answers: []\n");

    const log = join(served, "exec.jsonl");
    const run = sherpa(copy, ["gate", "run", "G3", "notes.feature", "--target", "ios", "--json"], { SHERPA_RECORDING: join(served, "recording.yaml"), SHERPA_TOOLS: join(served, "tools.yaml"), SHERPA_EXEC_LOG: log });
    expect(run.err).toBe("");
    const result = JSON.parse(run.out);
    expect(result.layers.map((l: any) => [l.name, l.status])).toEqual(gate.layers.map((l) => [l.name, l.status]));
    expect(result.status).toBe("pass");
    const report = (root: string) => parse(readFileSync(join(root, ".sherpa/reports/trace-notes.feature-ios.yaml"), "utf8")).scenarios;
    expect(report(copy)).toEqual(report(s.root));
    // Every program the spawned engine ran is in the log, with the project named {root}.
    const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
    expect(lines.length).toBe(tools.answers.length);
    expect(lines.every((l) => typeof l.program === "string" && Array.isArray(l.args) && typeof l.timeoutMs === "number" && !JSON.stringify(l).includes(copy))).toBe(true);
  }, 900_000);

  it("replays G4 on the composition through the CLI the same way: drift, integrated build and parity on both targets", async () => {
    const s = await frozenSample();
    await freeze(s, "notes.app");
    for (const target of ["ios", "android"]) expect((await api.generateRun(s, target)).ok).toBe(true);
    const copy = mkdtempSync(join(tmpdir(), "sherpa-oracle-"));
    cpSync(s.root, copy, { recursive: true });
    const served = mkdtempSync(join(tmpdir(), "sherpa-served-"));
    process.env["SHERPA_RECORD_SERVED"] = served;
    let gate: Awaited<ReturnType<typeof api.gateRun>>;
    try {
      gate = await api.gateRun(s, "G4", "notes.app");
    } finally {
      delete process.env["SHERPA_RECORD_SERVED"];
    }
    if (!existsSync(join(served, "recording.yaml"))) writeFileSync(join(served, "recording.yaml"), "answers: []\n");
    const run = sherpa(copy, ["gate", "run", "G4", "notes.app", "--json"], { SHERPA_RECORDING: join(served, "recording.yaml"), SHERPA_TOOLS: join(served, "tools.yaml") });
    expect(run.err).toBe("");
    const result = JSON.parse(run.out);
    expect(result.layers.map((l: any) => [l.name, l.status])).toEqual(gate.layers.map((l) => [l.name, l.status]));
    expect(result.layers.map((l: any) => l.status).slice(0, 3)).toEqual(["pass", "pass", "pass"]);
    const parity = (root: string) => parse(readFileSync(join(root, ".sherpa/reports/parity-notes.app.yaml"), "utf8"));
    expect(parity(copy).compared).toBe(parity(s.root).compared);
    expect(parity(copy).differences).toEqual([]);
  }, 900_000);

  it("refuses a tools file without a recording, and on the engine's own sample", () => {
    const copy = mkdtempSync(join(tmpdir(), "sherpa-oracle-"));
    cpSync(EXAMPLE, copy, { recursive: true });
    const tools = join(copy, "tools.yaml");
    writeFileSync(tools, "answers: []\n");
    const alone = sherpa(copy, ["gate", "run", "G3", "notes.feature", "--target", "ios", "--json"], { SHERPA_TOOLS: tools });
    expect(alone.code).toBe(5);
    expect(JSON.parse(alone.out).message).toMatch(/SHERPA_TOOLS is a test facility/);
    const sample = sherpa(EXAMPLE, ["status", "--json"], { SHERPA_TOOLS: tools, SHERPA_RECORDING: join(EXAMPLE, "fixtures/recording.yaml") });
    expect(sample.code).toBe(5);
    expect(JSON.parse(sample.out).message).toMatch(/SHERPA_TOOLS is refused on the engine's own sample/);
  }, 120_000);
});

describe("a cancellable run is a run like any other (0196)", () => {
  it("is answered from SHERPA_TOOLS and logged, in a change session and on the server", async () => {
    const { cancellable } = await import("../src/core/change/session.js");
    const dir = mkdtempSync(join(tmpdir(), "sherpa-stoppable-"));
    writeFileSync(join(dir, "tools.yaml"), "answers:\n  - program: xcodebuild\n    exit: 0\n    output: answered\n");
    process.env["SHERPA_TOOLS"] = join(dir, "tools.yaml");
    process.env["SHERPA_EXEC_LOG"] = join(dir, "exec.jsonl");
    try {
      const exec = cancellable(undefined, new AbortController().signal)!;
      const out = await exec("xcodebuild", ["-version"], { cwd: dir, timeoutMs: 1000 });
      expect(out).toEqual({ code: 0, output: "answered", timedOut: false });
      const stopped = new AbortController();
      stopped.abort();
      await expect(cancellable(undefined, stopped.signal)!("xcodebuild", [], { cwd: dir, timeoutMs: 1000 })).rejects.toThrow(/cancelled before xcodebuild ran/);
    } finally {
      delete process.env["SHERPA_TOOLS"];
      delete process.env["SHERPA_EXEC_LOG"];
    }
    const logged = readFileSync(join(dir, "exec.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    expect(logged.map((l) => [l.program, l.args])).toEqual([["xcodebuild", ["-version"]]]);
  });
});
