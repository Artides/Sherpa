import { execFile, spawn, type ChildProcess } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { hostname } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { Locked, lockPath, takeLock } from "../src/core/lock.js";
import { setBeforeRename, writeYaml } from "../src/core/store.js";
import { RpcServer } from "../src/server/rpc.js";
import { NOW, sampleCopy } from "./support/stand-in.js";

/**
 * One writer at a time across processes, and files written whole or not at all (S1-04). Another process holds the lock for
 * real: a child that takes it and waits.
 */
const REPO = resolve(__dirname, "..");
const TSX = join(REPO, "node_modules", ".bin", "tsx");
const run = promisify(execFile);
let child: ChildProcess | undefined;

afterEach(() => {
  child?.kill("SIGKILL");
  child = undefined;
  setBeforeRename();
});

/** A second process that takes the project's lock and holds it until it is killed. */
async function holder(root: string): Promise<ChildProcess> {
  const script = join(root, "hold.ts");
  writeFileSync(script, `import { takeLock } from ${JSON.stringify(join(REPO, "src/core/lock.ts"))};\ntakeLock(${JSON.stringify(root)}, "test: holds the lock");\nconsole.log("held");\nsetInterval(() => undefined, 1000);\n`);
  // Node itself, with tsx as its loader: the process that holds the lock is the one the test kills (tsx's own command runs a child).
  const proc = spawn(process.execPath, ["--import", "tsx", script], { cwd: REPO, stdio: ["ignore", "pipe", "inherit"] });
  await new Promise<void>((done, fail) => {
    proc.stdout!.on("data", (b: Buffer) => b.toString().includes("held") && done());
    proc.on("exit", (code) => fail(new Error(`the holder exited with ${code}`)));
  });
  return proc;
}

const cli = async (root: string, ...args: string[]): Promise<{ code: number; out: string }> => {
  try {
    const { stdout } = await run(TSX, [join(REPO, "src/cli/main.ts"), ...args, "--root", root, "--json"], { cwd: REPO });
    return { code: 0, out: stdout };
  } catch (error) {
    const e = error as { code: number; stdout: string };
    return { code: e.code, out: e.stdout };
  }
};

describe("one writer at a time across processes (S1-04)", () => {
  it("a write while another process holds the lock stops with exit 4 and names the holder; a read goes on; a lock whose process is gone is taken over", async () => {
    const root = sampleCopy();
    child = await holder(root);
    const held = JSON.parse(readFileSync(lockPath(root), "utf8"));
    expect(held).toMatchObject({ pid: child.pid, host: hostname(), command: "test: holds the lock" });

    // In this process: refused, with who holds it.
    expect(() => takeLock(root, "test")).toThrow(Locked);
    // Over the server: a write is paused (exit 4) with the holder; a read is answered.
    const rpc = new RpcServer(root, { now: NOW });
    const ask = (id: number, method: string, params: Record<string, unknown> = {}) => rpc.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params })) as Promise<any>;
    const write = await ask(1, "ir.link");
    expect(write.error.data).toMatchObject({ exit: 4, paused: true, holder: { pid: child.pid } });
    expect(write.error.message).toMatch(/another sherpa process is writing/);
    expect((await ask(2, "status")).result).toBeDefined();
    // On the command line: the same.
    expect((await cli(root, "ir", "link")).code).toBe(4);
    expect((await cli(root, "drift", "--target", "ios")).code).not.toBe(4);
    expect((await cli(root, "drift", "--target", "ios", "--restore")).code).toBe(4);

    // The holder dies without letting go: its lock is taken over.
    child.kill("SIGKILL");
    await new Promise((done) => child!.on("exit", done));
    const release = takeLock(root, "test: after the holder died");
    expect(JSON.parse(readFileSync(lockPath(root), "utf8"))).toMatchObject({ pid: process.pid });
    release();
    expect(existsSync(lockPath(root))).toBe(false);
    expect((await ask(3, "ir.link")).result).toBeDefined();
  }, 120_000);

  it("a stale lock left on this machine by a process that is gone is taken over; the lock is re-entrant in one process", () => {
    const root = sampleCopy();
    writeFileSync(lockPath(root), JSON.stringify({ pid: 999_999, host: hostname(), startedAt: NOW().toISOString(), command: "gone" }));
    const outer = takeLock(root, "outer");
    const inner = takeLock(root, "inner");
    inner();
    expect(existsSync(lockPath(root))).toBe(true);
    outer();
    expect(existsSync(lockPath(root))).toBe(false);
  });
});

describe("files are written whole or not at all (S1-04)", () => {
  it("a write that fails between its bytes and its rename leaves the old file and no temporary file", () => {
    const root = sampleCopy();
    const path = join(root, ".sherpa", "config.yaml");
    const before = readFileSync(path, "utf8");
    setBeforeRename(() => {
      throw new Error("killed between the write and the rename (injected)");
    });
    expect(() => writeYaml(path, { truncated: true })).toThrow(/injected/);
    expect(readFileSync(path, "utf8")).toBe(before);
    expect(readdirSync(join(root, ".sherpa")).filter((n) => n.endsWith(".sherpa-tmp"))).toEqual([]);
    setBeforeRename();
    writeYaml(path, { whole: true });
    expect(readFileSync(path, "utf8")).toMatch(/whole: true/);
  });
});
