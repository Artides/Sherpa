import { execFile, spawn } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

/**
 * A real kill (S1-00, P-B): a `sherpa flow next` process is killed with SIGKILL part way through a step that writes many files
 * (a refactor: made in a copy, then swapped in under the writer lock), and the same command run again by a new process ends
 * where a run nobody killed ends. The in-process harness (`resume.test.ts`) stops steps at each write; this test stops the
 * process itself, wherever it happens to be.
 */

const REPO = process.cwd();
const TSX = join(REPO, "node_modules/.bin/tsx");
const SAMPLE = join(REPO, "examples/notes");
const LONG = 900_000;
const run = promisify(execFile);

const sherpa = (root: string, ...args: string[]) =>
  run(TSX, [join(REPO, "src/cli/main.ts"), ...args, "--root", root, "--json"], { cwd: REPO }).catch((e: { code: number; stdout: string; stderr: string }) => {
    throw new Error(`sherpa ${args.join(" ")} exited ${e.code}: ${e.stdout.slice(0, 600)} ${e.stderr.slice(0, 600)}`);
  });

function copy(): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-kill-"));
  cpSync(SAMPLE, root, { recursive: true, filter: (from) => !/[/\\]\.sherpa[/\\](runs|cache)$/.test(from) });
  return root;
}

/** `.sherpa` as it is, without the run logs, caches, the lock, a swap in progress and times: what both runs must leave the same. */
function spec(root: string): Record<string, string> {
  const out: Record<string, string> = {};
  const walk = (rel: string) => {
    for (const entry of readdirSync(join(root, rel), { withFileTypes: true })) {
      const path = `${rel}/${entry.name}`;
      if (/^\.sherpa\/(runs|cache|\.lock)$|^\.sherpa\/changes\/[^/]+\/apply$/.test(path)) continue;
      if (entry.isDirectory()) walk(path);
      // Each process stamps the time it ran: not part of the end compared.
      else out[path] = readFileSync(join(root, path), "utf8").replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z/g, "<time>");
    }
  };
  walk(".sherpa");
  return out;
}

/** Starts `flow next` and kills it with SIGKILL after `ms`; gives whether it was still running then. */
function killedAfter(root: string, id: string, ms: number): Promise<boolean> {
  return new Promise((resolve) => {
    // Node itself, with tsx as its loader: the signal must reach the process that writes, not a wrapper that starts it.
    const child = spawn(process.execPath, ["--import", "tsx", join(REPO, "src/cli/main.ts"), "flow", "next", id, "--root", root, "--json"], { cwd: REPO, stdio: "ignore" });
    let ended = false;
    child.on("exit", () => {
      ended = true;
    });
    setTimeout(() => {
      const running = !ended;
      if (running) child.kill("SIGKILL");
      child.on("close", () => resolve(running));
      if (!running) resolve(false);
    }, ms);
  });
}

describe("a step killed by a signal resumes (S1-00, real process)", () => {
  it("a refactor's `flow next` killed at several points ends, run again, where a run nobody killed ends", async () => {
    const start = async (root: string): Promise<string> => JSON.parse((await sherpa(root, "flow", "spec", "--ir", "notes.feature", "--rename", "NotEditable=ReadOnly")).stdout)["change"]["id"];
    const reference = copy();
    const id = await start(reference);
    const began = Date.now();
    await sherpa(reference, "flow", "next", id);
    const took = Date.now() - began;
    const expected = spec(reference);
    expected[`.sherpa/changes/${id}.yaml`] = JSON.stringify(parse(expected[`.sherpa/changes/${id}.yaml`]!));
    expect(JSON.stringify(expected)).toContain("ReadOnly");
    let killed = 0;
    for (const share of [0.55, 0.7, 0.8, 0.9, 0.97]) {
      const root = copy();
      expect(await start(root)).toBe(id);
      if (await killedAfter(root, id, Math.round(took * share))) killed += 1;
      // A new writer takes the lock of the dead one and finishes or drops its swap (a read does not); `ir link` changes nothing
      // on a whole project. Then the step runs again if it is not done.
      await sherpa(root, "ir", "link");
      const again = JSON.parse((await sherpa(root, "flow", "status", id)).stdout);
      if (again["next"] === "refactor") await sherpa(root, "flow", "next", id);
      const state = spec(root);
      // Killed after the step's work and before its mark: the record still says it runs, and the flow's status counts it done;
      // the person's next act writes that (S1-00). The end is compared as that act leaves it.
      const record = `.sherpa/changes/${id}.yaml`;
      const data = parse(state[record]!);
      // The status counts the step done when it no longer proposes to run it (the work is on disk); the record says so only
      // after the next act.
      if (data.running === "refactor" && again["next"] !== "refactor") {
        data.steps = [...(data.steps ?? []), data.running];
        delete data.running;
      }
      state[record] = JSON.stringify(data);
      expect(Object.keys(state).filter((p) => p.endsWith(".sherpa-tmp")), `killed at ${share}`).toEqual([]);
      expect(state, `killed at ${share} of ${took} ms`).toEqual(expected);
      expect(existsSync(join(root, ".sherpa/changes", id, "apply")), `killed at ${share}`).toBe(false);
    }
    // At least some of the kills landed while the step ran (the others found it done: still a valid end).
    expect(killed).toBeGreaterThan(0);
  }, LONG);
});
