import { closeSync, existsSync, openSync, readFileSync, realpathSync, unlinkSync, writeSync } from "node:fs";
import { hostname } from "node:os";
import { join } from "node:path";
import { clockNow } from "./clock.js";
import { finishSwaps } from "./swap.js";

/**
 * One writer at a time across processes (S1-04): an advisory lock, `.sherpa/.lock`, made with O_EXCL. The CLI takes it for a
 * command that writes; the server takes it for each queued write, not for its lifetime, so a CLI can run between two calls.
 * Within one process it is re-entrant. A lock whose process is gone (same host, no such PID) is taken over.
 */
export interface LockHolder {
  pid: number;
  host: string;
  startedAt: string;
  command: string;
}

/** Another sherpa process is writing: exit 4, the call can be run again once it is done. */
export class Locked extends Error {
  constructor(readonly holder: LockHolder) {
    super(`another sherpa process is writing (${holder.command}, PID ${holder.pid} on ${holder.host}, since ${holder.startedAt}); run this again once it is done`);
  }
}

const held = new Map<string, number>();

export const lockPath = (root: string): string => join(root, ".sherpa", ".lock");

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}

function holderOf(path: string): LockHolder | undefined {
  try {
    return JSON.parse(readFileSync(path, "utf8")) as LockHolder;
  } catch {
    return undefined;
  }
}

/** Takes the lock of the project at `root` for `command`; gives the function that lets it go. A project with no `.sherpa/` has nothing to lock. */
export function takeLock(root: string, command: string): () => void {
  if (!existsSync(join(root, ".sherpa"))) return () => undefined;
  const key = realpathSync(root);
  const depth = held.get(key) ?? 0;
  if (depth > 0) {
    held.set(key, depth + 1);
    return once(key);
  }
  const path = lockPath(root);
  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      const fd = openSync(path, "wx");
      writeSync(fd, `${JSON.stringify({ pid: process.pid, host: hostname(), startedAt: clockNow().toISOString(), command } satisfies LockHolder)}\n`);
      closeSync(fd);
      held.set(key, 1);
      // A swap a writer left part way is finished before anything else changes the project (S1-02, P-B).
      try {
        finishSwaps(root);
      } catch (error) {
        once(key)();
        throw error;
      }
      return once(key);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
      const holder = holderOf(path);
      // A lock left by a process that is gone, on this machine, or one that cannot be read: taken over.
      if (!holder || (holder.host === hostname() && holder.pid !== process.pid && !alive(holder.pid))) {
        try {
          unlinkSync(path);
        } catch {
          // Someone else took it over first: the next attempt says who holds it.
        }
        continue;
      }
      throw new Locked(holder);
    }
  }
  throw new Locked(holderOf(path) ?? { pid: 0, host: "unknown", startedAt: "", command: "unknown" });
}

function once(key: string): () => void {
  let done = false;
  return () => {
    if (done) return;
    done = true;
    const depth = (held.get(key) ?? 1) - 1;
    if (depth > 0) {
      held.set(key, depth);
      return;
    }
    held.delete(key);
    const path = join(key, ".sherpa", ".lock");
    if (holderOf(path)?.pid === process.pid) {
      try {
        unlinkSync(path);
      } catch {
        // Gone already.
      }
    }
  };
}

/** Runs `work` holding the lock. */
export async function withLock<T>(root: string, command: string, work: () => Promise<T> | T): Promise<T> {
  const release = takeLock(root, command);
  try {
    return await work();
  } finally {
    release();
  }
}
