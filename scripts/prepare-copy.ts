// A copy of the notes sample where experiments and live tests can run (S0-15, 0174):
//
//   npx tsx scripts/prepare-copy.ts <folder> [--answer <text>]
//
// The folder must not exist or be empty. The copy gets the sample's files (not the per-machine cache or build products),
// a git repository at that base, a simulated signer (`approvers simulate`, a throwaway key in the settings directory), and
// the sample's open question Q-1 answered with the owner's answer of 14 December (T3) unless --answer gives another text:
// unanswered, Q-1 parks every IR of the sample from 2026-12-24 under the real clock (N-1). Prints the copy's folder and the
// simulated signer's key, one per line. Never run on the repository's own sample: it refuses any folder inside the engine.
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, realpathSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import * as api from "../src/core/api.js";

/** The owner's answer to Q-1 of the sample's brief (docs/followup/plan.md, T3). */
export const Q1_ANSWER = "No, archived notes are not shown anywhere.";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const SAMPLE = join(REPO, "examples", "notes");

/** Copies the sample into `folder` and prepares it; returns the copy's root and the simulated signer's key. */
export function prepareCopy(folder: string, answer: string = Q1_ANSWER): { root: string; key: string } {
  const root = resolve(folder);
  const within = (base: string, path: string) => {
    const r = relative(base, path);
    return !r.startsWith("..") && !r.startsWith("/");
  };
  const refuse = () => new Error(`${root} is inside the engine's repository: a copy lives outside it`);
  if (within(REPO, root) || within(realpathSync(REPO), root)) throw refuse();
  if (existsSync(root) && readdirSync(root).length > 0) throw new Error(`${root} is not empty`);
  mkdirSync(root, { recursive: true });
  if (within(realpathSync(REPO), realpathSync(root))) throw refuse();
  cpSync(SAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.swiftpm|\.build)$/.test(from) });
  const git = (...args: string[]) => execFileSync("git", ["-c", "user.name=sherpa copy", "-c", "user.email=copy@localhost", ...args], { cwd: root, stdio: "pipe" });
  git("init", "-q");
  git("add", "-A");
  git("commit", "-q", "-m", "the notes sample, as copied");
  const { key } = api.approversSimulate(root);
  if (api.inboxList(root).questions.some((q) => q.id === "Q-1" && q.subject.kind === "brief" && q.status !== "closed")) api.questionClose(root, "notes", "Q-1", { answer, key });
  return { root, key };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [folder, ...rest] = process.argv.slice(2);
  if (!folder) {
    console.error("usage: npx tsx scripts/prepare-copy.ts <folder> [--answer <text>]");
    process.exit(2);
  }
  const at = rest.indexOf("--answer");
  const { root, key } = prepareCopy(folder, at >= 0 ? rest[at + 1] ?? Q1_ANSWER : Q1_ANSWER);
  console.log(root);
  console.log(key);
}
