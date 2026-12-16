import { spawn } from "node:child_process";
import { cpSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { clockNow, clockRefusal, clockShifted, resetClock, setClock } from "../src/core/clock.js";
import * as api from "../src/core/api.js";
import { prepareCopy, Q1_ANSWER } from "../scripts/prepare-copy.js";
import { EXAMPLE, REPO } from "./support/stand-in.js";

// S0-15 (0174): the sample's Q-1 parks every IR from 2026-12-24 under the real clock; a test run may start the clock elsewhere.
const HOME = mkdtempSync(join(tmpdir(), "sherpa-clock-home-"));
process.env["SHERPA_HOME"] = HOME;
const RECORDING = join(EXAMPLE, "fixtures", "recording.yaml");
const call = (id: number, method: string, params?: unknown) => JSON.stringify({ jsonrpc: "2.0", id, method, ...(params !== undefined ? { params } : {}) });

/** The sample as committed (brief and approvals included), outside the repository, with a simulated signer. */
function fullCopy(): { root: string; key: string } {
  const root = join(mkdtempSync(join(tmpdir(), "sherpa-clock-")), "notes");
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.swiftpm|\.build)$/.test(from) });
  return { root, key: api.approversSimulate(root).key };
}

/** `sherpa serve` started the way a client starts it, given lines of JSON-RPC on standard input; its answers by id. */
async function serve(root: string, args: string[], lines: string[], env: Record<string, string | undefined> = { SHERPA_RECORDING: RECORDING }): Promise<{ code: number | null; answers: Map<number, any>; stderr: string }> {
  const child = spawn(process.execPath, [join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "src", "cli", "main.ts"), "serve", "--root", root, "--watch", "0", ...args], {
    stdio: ["pipe", "pipe", "pipe"],
    env: { ...process.env, ...env },
  });
  let out = "";
  let stderr = "";
  child.stdout.on("data", (chunk: Buffer) => (out += chunk.toString("utf8")));
  child.stderr.on("data", (chunk: Buffer) => (stderr += chunk.toString("utf8")));
  child.stdin.end(lines.map((l) => `${l}\n`).join(""));
  const code = await new Promise<number | null>((resolve) => child.on("close", resolve));
  const answers = new Map<number, any>();
  for (const l of out.trim().split("\n").filter(Boolean)) {
    const m = JSON.parse(l);
    if (m.id !== undefined) answers.set(m.id, m);
  }
  return { code, answers, stderr };
}

/**
 * Asks the served engine for G1's packet of the brief, then gives a release approval on the brief with `key`: the answer. A
 * question that parks the brief answers first (exit 3); past it, the act goes on to G5, which the sample does not reach.
 */
async function approveG1(root: string, now: string, key: string): Promise<any> {
  const packet = await serve(root, ["--now", now], [call(0, "rpc.hello", { protocol: "1.1" }), call(1, "gate.packet", { gate: "G1", artifact: "notes" })]);
  const hash = packet.answers.get(1)?.result?.packetHash as string | undefined;
  const approved = await serve(root, ["--now", now], [call(0, "rpc.hello", { protocol: "1.1" }), call(2, "gate.approve", { gate: "G5", artifact: "notes", packet: hash ?? "sha256:none", key })]);
  return approved.answers.get(2);
}

describe("the clock (S0-15)", () => {
  afterEach(() => resetClock());

  it("stands at the instant given for the whole process (0195)", async () => {
    expect(clockShifted()).toBe(false);
    setClock("2026-12-28T10:00:00Z");
    expect(clockShifted()).toBe(true);
    expect(clockNow().toISOString()).toBe("2026-12-28T10:00:00.000Z");
    await new Promise((done) => setTimeout(done, 5));
    expect(clockNow().toISOString()).toBe("2026-12-28T10:00:00.000Z");
    expect(() => setClock("next tuesday")).toThrow(/ISO date/);
  });

  it("is refused without a recording, and on the engine's own sample even with one", () => {
    const { root } = fullCopy();
    expect(clockRefusal(root, {})).toMatch(/only with SHERPA_RECORDING/);
    expect(clockRefusal(root, { SHERPA_RECORDING: RECORDING })).toBeUndefined();
    expect(clockRefusal(EXAMPLE, { SHERPA_RECORDING: RECORDING })).toMatch(/engine's own sample/);
  });

  it("sherpa serve with --now: G1 of the sample is parked by Q-1 after 2026-12-24, and not before", async () => {
    const { root, key } = fullCopy();
    const late = await approveG1(root, "2026-12-28T10:00:00Z", key);
    expect(late.error).toBeDefined();
    expect(late.error.data.exit).toBe(3);
    expect(late.error.message).toMatch(/notes is parked: Q-1/);
    // Before the parking date the same call is not held back by the question: it goes on to the gate.
    const early = await approveG1(root, "2026-12-15T10:00:00Z", key);
    expect(early.error?.data?.exit).not.toBe(3);
    expect(early.error?.message ?? "").not.toMatch(/parked/);
  }, 180000);

  it("sherpa serve refuses --now without a recording, and on the engine's own sample", async () => {
    const { root } = fullCopy();
    const bare = await serve(root, ["--now", "2026-12-15"], [call(0, "rpc.hello", { protocol: "1.1" })], { SHERPA_RECORDING: undefined });
    expect(bare.code).toBe(5);
    expect(bare.stderr).toMatch(/test facility/);
    expect(bare.answers.size).toBe(0);
    const sample = await serve(EXAMPLE, ["--now", "2026-12-15"], [call(0, "rpc.hello", { protocol: "1.1" })]);
    expect(sample.code).toBe(5);
    expect(sample.stderr).toMatch(/engine's own sample/);
  }, 120000);

  it("a copy prepared by scripts/prepare-copy.ts has Q-1 answered, so nothing parks after 2026-12-24", async () => {
    const folder = join(mkdtempSync(join(tmpdir(), "sherpa-prepared-")), "notes");
    const { root, key } = prepareCopy(folder);
    const late = new Date("2027-01-15T10:00:00Z");
    expect(api.inboxList(root, late).questions.find((q) => q.id === "Q-1")).toBeUndefined();
    expect(api.inboxList(root, late).questions.filter((q) => q.status === "parked")).toEqual([]);
    const approved = await approveG1(root, "2027-01-15T10:00:00Z", key);
    expect(approved.error?.data?.exit).not.toBe(3);
    expect(approved.error?.message ?? "").not.toMatch(/parked/);
    expect(() => prepareCopy(join(REPO, "examples", "copy-inside"))).toThrow(/inside the engine's repository/);
    expect(Q1_ANSWER).toBe("No, archived notes are not shown anywhere.");
  }, 180000);
});
