import { spawnSync } from "node:child_process";
import { tempFolder } from "./random.js";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { parse, stringify } from "yaml";
import { Refused } from "./refused.js";

/**
 * Signatures of people, with their SSH keys and nothing else: `ssh-keygen -Y sign` on their machine, `ssh-keygen -Y verify`
 * against the keys the project lists. The engine never holds a private key; it names the file, or the agent holds it.
 *
 * The limit, as the brief states it: a key with no passphrase and no hardware confirmation can be used by any program that
 * runs as the person on the same machine, an agent included. A signature proves the key, not the hand.
 */

export const NAMESPACES = { approval: "sherpa-approval", approvers: "sherpa-approvers", ratification: "sherpa-ratification", baseline: "sherpa-baseline", answer: "sherpa-answer", release: "sherpa-release" } as const;
export type Namespace = (typeof NAMESPACES)[keyof typeof NAMESPACES];

/** What is signed: the JSON of the value with its keys in order, so two programs sign the same bytes. */
export function canonical(value: unknown): string {
  const sort = (v: unknown): unknown => (Array.isArray(v) ? v.map(sort) : v && typeof v === "object" ? Object.fromEntries(Object.keys(v as object).sort().map((k) => [k, sort((v as Record<string, unknown>)[k])])) : v);
  return JSON.stringify(sort(value));
}

/** `SHA256:<base64>` of a public key line, as `ssh-keygen -l` prints it. */
export function fingerprintOf(publicKey: string): string {
  const blob = publicKey.trim().split(/\s+/)[1];
  if (!blob) throw new Error(`not an SSH public key: ${publicKey.slice(0, 40)}`);
  return `SHA256:${createHash("sha256").update(Buffer.from(blob, "base64")).digest("base64").replace(/=+$/, "")}`;
}

/** Signs on the person's machine. `key` is the private key file, or the public key of a key the SSH agent holds. */
export function sign(data: string, namespace: Namespace, key: string): string {
  if (!existsSync(key)) throw new Error(`there is no key file ${key}`);
  const run = spawnSync("ssh-keygen", ["-Y", "sign", "-f", key, "-n", namespace], { input: data, encoding: "utf8" });
  if (run.error) throw new Error(`ssh-keygen could not start: ${run.error.message}`);
  if (run.status !== 0 || !run.stdout.includes("BEGIN SSH SIGNATURE")) throw new Error(`ssh-keygen did not sign: ${(run.stderr || run.stdout).trim().slice(0, 300)}`);
  return run.stdout.trim();
}

/** Whether the signature is of these bytes, in this namespace, by this public key. */
/**
 * What `ssh-keygen -Y verify` answered, by the hash of everything it was given (S0-09): the same data, signature, namespace and
 * key always give the same answer, so a status that reads every record runs it once per record, not once per question.
 */
const verified = new Map<string, boolean>();

export function verify(data: string, signature: string, namespace: Namespace, publicKey: string): boolean {
  const key = createHash("sha256").update(JSON.stringify([data, signature, namespace, publicKey])).digest("hex");
  const known = verified.get(key);
  if (known !== undefined) return known;
  const answer = verifyOnce(data, signature, namespace, publicKey);
  if (verified.size >= 10_000) verified.clear();
  verified.set(key, answer);
  return answer;
}

function verifyOnce(data: string, signature: string, namespace: Namespace, publicKey: string): boolean {
  const dir = tempFolder(join(tmpdir(), "sherpa-verify-"));
  try {
    const [type, blob] = publicKey.trim().split(/\s+/);
    writeFileSync(join(dir, "allowed"), `signer namespaces="${namespace}" ${type} ${blob}\n`);
    writeFileSync(join(dir, "sig"), `${signature.trim()}\n`);
    const run = spawnSync("ssh-keygen", ["-Y", "verify", "-f", join(dir, "allowed"), "-I", "signer", "-n", namespace, "-s", join(dir, "sig")], { input: data, encoding: "utf8" });
    return run.status === 0;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * The person's settings, outside every repository: which key signs, and which roots of the approvers file the person trusts.
 * A file in the repository can never set them. `SHERPA_HOME` moves the folder (tests, CI); `SHERPA_TRUSTED_ROOTS` adds roots (CI).
 */
export interface UserSettings {
  key?: string;
  trustedRoots?: string[];
  /** Run by "sherpa inbox notify" once per event, the event as JSON on its input. Only ever read from here, never from a project. */
  notify?: { command?: string };
}

export function settingsDir(): string {
  return process.env["SHERPA_HOME"] ?? join(homedir(), ".config", "sherpa");
}

export function loadSettings(): UserSettings {
  const path = join(settingsDir(), "settings.yaml");
  const data = existsSync(path) ? ((parse(readFileSync(path, "utf8")) ?? {}) as UserSettings) : {};
  const extra = (process.env["SHERPA_TRUSTED_ROOTS"] ?? "").split(/[\s,]+/).filter(Boolean);
  return { ...data, trustedRoots: [...(data.trustedRoots ?? []), ...extra] };
}

export function saveSettings(settings: UserSettings): string {
  const path = join(settingsDir(), "settings.yaml");
  const own = existsSync(path) ? ((parse(readFileSync(path, "utf8")) ?? {}) as UserSettings) : {};
  const merged = { ...own, ...settings };
  mkdirSync(settingsDir(), { recursive: true });
  writeFileSync(path, `# sherpa: this person's settings. Never in a repository.\n${stringify(merged)}`);
  return path;
}

/** Whether a project signs its acts (P-D, OD-10, 0179): `signing` in `.sherpa/config.yaml`, `none` unless it says `ssh`. */
export type SigningMode = "none" | "ssh";

export function signingMode(root: string): SigningMode {
  const path = join(root, ".sherpa", "config.yaml");
  const data = existsSync(path) ? ((parse(readFileSync(path, "utf8")) ?? {}) as Record<string, unknown>) : {};
  return data["signing"] === "ssh" ? "ssh" : "none";
}

/**
 * The key that signs: the one given, else the one in the person's settings. Never a key the person did not name: no
 * `~/.ssh/id_ed25519` taken by default (OD-10). Refused (exit 5) when there is none.
 */
export function signingKey(given?: string): string {
  const key = given ?? loadSettings().key;
  if (key === undefined) throw new Refused("signing/no-key", `this is signed with an SSH key, and none was named: pass --key <file>, or set key in ${join(settingsDir(), "settings.yaml")}`);
  if (!existsSync(key)) throw new Refused("signing/no-key", `no key to sign with: ${key} does not exist; pass --key <file>, or set key in ${join(settingsDir(), "settings.yaml")}`);
  return key;
}

/**
 * The key an act of a person is signed with (an approval, an answer, a decision): none when the project does not sign, and a
 * key given then is not used; with `signing: ssh`, the key of `signingKey`, refused when there is none (S1-17).
 */
export function actKey(root: string, given?: string): string | undefined {
  if (signingMode(root) !== "ssh") return undefined;
  try {
    return signingKey(given);
  } catch (error) {
    if (error instanceof Refused) throw new Refused("signing/no-key", `${error.message} (this project signs its acts: signing: ssh in .sherpa/config.yaml)`);
    throw error;
  }
}

/** Where the key of an act came from: the one the person passed, or the one of their settings. */
export function keySource(key: string): "given" | "settings" {
  return loadSettings().key === key ? "settings" : "given";
}

/**
 * Who gives an act when the project does not sign: the git author of this machine, as git would write it in a commit
 * (`git var GIT_AUTHOR_IDENT`: GIT_AUTHOR_NAME and GIT_AUTHOR_EMAIL, else user.name and user.email). Refused when git has none:
 * nobody is guessed.
 */
export function gitAuthor(root: string): { name: string; email: string } {
  const out = spawnSync("git", ["var", "GIT_AUTHOR_IDENT"], { cwd: existsSync(root) ? root : undefined, encoding: "utf8" });
  const found = /^(.*) <([^>]*)> \d+ [+-]\d{4}$/.exec((out.stdout ?? "").trim());
  if (out.status !== 0 || !found) throw new Refused("act/no-author", "an act records who gave it, and git does not say who you are: set git config user.name and user.email");
  return { name: found[1]!, email: found[2]! };
}
