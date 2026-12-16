import { compareText } from "../util.js";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, realpathSync, renameSync } from "node:fs";
import { join } from "node:path";
import { irHash } from "../ir/link.js";
import { Paths } from "../store.js";
import { Workspace } from "../workspace.js";
import { changesDir, loadChange, saveChange, type ChangeBase, type ChangeRecord, type ChangeStatus } from "../backport/change.js";
import { clockNow } from "../clock.js";

/**
 * The base of a Change (M13, 0110): what it started from, and whether that moved under it. A Change whose base moved is
 * `behind`: its signed decisions no longer count, the gate approvals its Result gave are set aside, and every step but a
 * rebase refuses it. The base is the frozen IRs of the project and, when the Change has a branch, the head of the branch it
 * came from.
 */

export class ChangeBehind extends Error {}

/** Every frozen version of the project, `id@version` → the hash of its content. */
export function frozenNow(root: string): Record<string, string> {
  const ws = Workspace.load(root);
  const out: Record<string, string> = {};
  for (const [id, copies] of ws.frozen) for (const copy of copies) out[`${id}@${copy.version}`] = irHash(copy.data);
  return Object.fromEntries(Object.entries(out).sort(([a], [b]) => compareText(a, b)));
}

const run = (root: string, args: string[]): string => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();

/** Whether the root is the top of a git work tree (a worktree included). */
export function isGitRoot(root: string): boolean {
  try {
    return realpathSync(run(root, ["rev-parse", "--show-toplevel"])) === realpathSync(root);
  } catch {
    return false;
  }
}

export function gitHead(root: string, ref = "HEAD"): string | undefined {
  try {
    return run(root, ["rev-parse", "--verify", "--quiet", ref]);
  } catch {
    return undefined;
  }
}

export function currentBranch(root: string): string | undefined {
  try {
    const name = run(root, ["rev-parse", "--abbrev-ref", "HEAD"]);
    return name === "HEAD" ? undefined : name;
  } catch {
    return undefined;
  }
}

/** Runs git in the project, as the Change's branch and worktree need it. */
export function git(root: string, ...args: string[]): string {
  return run(root, args);
}

export function baseOf(root: string, now: Date, withGit: boolean): ChangeBase {
  const branch = withGit ? currentBranch(root) : undefined;
  const commit = withGit ? gitHead(root) : undefined;
  return { at: now.toISOString(), frozen: frozenNow(root), ...(branch ? { branch } : {}), ...(commit ? { commit } : {}) };
}

/** Why the Change's base moved, or nothing. The versions the Change froze itself are its own work, not a move of the base. */
export function behindReason(root: string, change: ChangeRecord): string | undefined {
  const base = change.base;
  if (!base) return undefined;
  const own = new Set(change.made ?? []);
  const now = frozenNow(root);
  const moved: string[] = [];
  for (const [key, hash] of Object.entries(now)) {
    if (own.has(key)) continue;
    if (!(key in base.frozen)) moved.push(`${key} was frozen since the Change started`);
    else if (base.frozen[key] !== hash) moved.push(`${key} is not what it was when the Change started`);
  }
  for (const key of Object.keys(base.frozen)) if (!(key in now)) moved.push(`${key} is gone`);
  if (base.branch && base.commit && change.branch) {
    const head = gitHead(root, `refs/heads/${base.branch}`);
    if (head && head !== base.commit) moved.push(`${base.branch} moved from ${base.commit.slice(0, 12)} to ${head.slice(0, 12)}`);
  }
  return moved.length > 0 ? moved.join("; ") : undefined;
}

/** Where the approvals a voided Result gave are set aside: out of the approvals folder, so no gate counts them. */
export const voidedDir = (root: string, id: string): string => join(changesDir(root), id, "voided");

/** The G2 approvals that froze the versions a Change made: they stay, as the freezes do (S1-08, C-3). */
function keptApprovals(root: string, change: ChangeRecord): Set<string> {
  const ws = Workspace.load(root);
  const kept = new Set<string>();
  for (const made of change.made ?? []) {
    const [id, version] = made.split("@") as [string, string];
    const copy = (ws.frozen.get(id) ?? []).find((c) => c.version === version);
    const approval = (copy?.data["frozen"] as { approval?: string } | undefined)?.approval;
    if (approval) kept.add(approval);
  }
  return kept;
}

/**
 * Marks the Change behind: its decisions move to `voided`, and the approvals of its Result are set aside, except the G2
 * approvals of what it froze, which stay with the frozen versions (S1-08). A Result already applied keeps its Behavior: the
 * IR it was about is frozen, so there is nothing left to sign it for.
 */
function fallBehind(root: string, change: ChangeRecord, why: string, now: Date): ChangeRecord {
  const at = now.toISOString();
  const voided = change.voided ?? [];
  const applied = change.result?.applied === true;
  for (const round of change.rounds) {
    if (!round.behavior || applied) continue;
    voided.push({ what: `behavior of round ${round.n}`, at, why });
    delete round.behavior;
  }
  if (change.result) {
    const kept = keptApprovals(root, change);
    const approvals = change.result.approvals.filter((a) => !kept.has(a));
    mkdirSync(voidedDir(root, change.id), { recursive: true });
    for (const a of approvals) {
      const from = join(new Paths(root).approvals(), `${a}.yaml`);
      if (existsSync(from)) renameSync(from, join(voidedDir(root, change.id), `${a}.yaml`));
    }
    voided.push({ what: "result", at, why, approvals });
    delete change.result;
  }
  // A packet staged for a signature is void with the decisions: it is asked for again after the rebase.
  const { asked: _asked, ...rest } = change;
  return { ...rest, voided, before: change.status, status: "behind" };
}

/** Never behind: a finished flow (what it did is done, N-15), and the stub of a flow that lives in a worktree (S1-10). */
const FINISHED: readonly ChangeStatus[] = ["done", "closed", "elsewhere"];

/**
 * The guard every step of a Change goes through: refuses a Change that is behind, and makes behind one whose base moved.
 * Read-only callers use `look`, which records nothing (S1-03).
 */
export function guard(root: string, id: string, now: Date = clockNow()): ChangeRecord {
  const change = loadChange(root, id);
  if (change.status === "behind") throw new ChangeBehind(`${id} is behind its base: rebase it ("change rebase") before going on`);
  if (FINISHED.includes(change.status)) return change;
  const why = behindReason(root, change);
  if (!why) return change;
  saveChange(root, fallBehind(root, change, why, now));
  throw new ChangeBehind(`${id} is behind its base (${why}): its decisions no longer count; rebase it ("change rebase") before going on`);
}

/**
 * Looks whether the base moved, and writes nothing (S1-03, C-4): a read never makes a flow behind. The next write's `guard`
 * records the move; until then `behind` is given beside a record that does not say it yet.
 */
export function look(root: string, id: string): { change: ChangeRecord; behind?: string } {
  const change = loadChange(root, id);
  if (change.status === "behind") return { change, behind: behindReason(root, change) ?? change.voided?.at(-1)?.why ?? "the base moved" };
  if (FINISHED.includes(change.status)) return { change };
  const why = behindReason(root, change);
  return why ? { change, behind: why } : { change };
}

/**
 * Takes the new base and sends the Change back to the first decision it lost: Behavior is signed again on the same
 * scenarios, a Result is asked for again. What was frozen stays frozen: a freeze is not undone, and a new Result
 * skips it.
 */
export function rebase(root: string, id: string, now: Date): ChangeRecord {
  let change = loadChange(root, id);
  if (change.status !== "behind") {
    const why = behindReason(root, change);
    if (!why || FINISHED.includes(change.status)) throw new Error(`${id} is not behind its base: nothing to rebase`);
    // A read does not record the move (S1-03): the rebase records it, then takes the new base.
    change = fallBehind(root, change, why, now);
  }
  const voided = change.voided ?? [];
  const lost = voided.filter((v) => v.at >= (voided.at(-1)?.at ?? ""));
  const before: ChangeStatus = change.before ?? change.status;
  // After a Result was given, the flow goes back to asking for it again, never to scenarios of an IR it froze (S1-08).
  const afterResult = before === "result" || before === "done";
  const behavior = !afterResult && lost.some((v) => v.what.startsWith("behavior")) && change.rounds.at(-1)?.added.length;
  const status: ChangeStatus = behavior ? "scenarios" : afterResult ? (change.route === "token" ? "token" : change.route === "neutral" || change.route === "platform-only" ? "neutral" : "ready") : before;
  const withGit = change.branch !== undefined && isGitRoot(root);
  const next: ChangeRecord = { ...change, status, base: { ...baseOf(root, now, false), ...(withGit && change.base?.branch ? { branch: change.base.branch, commit: gitHead(root, `refs/heads/${change.base.branch}`)! } : {}) } };
  delete next.before;
  saveChange(root, next);
  return next;
}
