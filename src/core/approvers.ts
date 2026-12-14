import { existsSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parse, stringify } from "yaml";
import { Paths, listFiles, writeText } from "./store.js";
import { NAMESPACES, canonical, fingerprintOf, loadSettings, sign, verify } from "./signing.js";
import { sha256 } from "./util.js";

/**
 * Who may approve, and as what. The file is a chain of versions under `.sherpa/approvers/`, `0001.yaml` and on:
 * each version is signed by an owner of the version before it, and the first by an owner it lists itself. The engine
 * trusts the chain only when its first version is a root the person's settings trust (outside the repository), so a
 * project cannot be handed a new chain of strangers. No version counts unless the whole chain up to it holds.
 *
 * The limit: whoever holds an owner's key can sign a new version; the chain proves which key signed each change.
 */

export type Role = "owner" | `port-owner:${string}` | `platform-expert:${string}`;

export interface Person {
  id: string;
  name: string;
  key: string;
  roles: Role[];
}

export interface ApproversVersion {
  version: number;
  previous: string | null;
  people: Person[];
  signedBy: string;
  signature: string;
}

export interface Approvers {
  people: Person[];
  /** The hash of the first version: the root a person's settings must trust. */
  root?: string;
  /** Why the chain is not trusted. When there is one, nobody may approve. */
  problems: string[];
  versions: number;
}

const ROLE = /^(owner|port-owner:[\w.-]+|platform-expert:[\w.-]+)$/;

export function approversDir(root: string): string {
  return join(new Paths(root).dir, "approvers");
}

function signedPart(v: ApproversVersion): string {
  return canonical({ version: v.version, previous: v.previous, people: v.people, signedBy: v.signedBy });
}

function shapeProblems(v: ApproversVersion, file: string): string[] {
  const out: string[] = [];
  if (!Array.isArray(v.people) || v.people.length === 0) out.push(`${file} lists nobody`);
  const ids = new Set<string>();
  for (const p of v.people ?? []) {
    if (!/^[a-z][a-z0-9-]*$/.test(p.id ?? "")) out.push(`${file}: a person's id is lower case letters, digits and dashes: ${p.id}`);
    if (ids.has(p.id)) out.push(`${file}: ${p.id} is listed twice`);
    ids.add(p.id);
    try {
      fingerprintOf(p.key ?? "");
    } catch {
      out.push(`${file}: ${p.id} has no SSH public key`);
    }
    for (const r of p.roles ?? []) if (!ROLE.test(r)) out.push(`${file}: ${p.id} has a role sherpa does not know: ${r}`);
  }
  return out;
}

/** Reads and checks the whole chain. */
export function loadApprovers(root: string): Approvers {
  const files = listFiles(approversDir(root), ".yaml");
  if (files.length === 0) return { people: [], problems: ["there is no approvers file: .sherpa/approvers/0001.yaml"], versions: 0 };
  const problems: string[] = [];
  let before: { version: ApproversVersion; text: string } | undefined;
  let first: string | undefined;
  for (const [i, path] of files.entries()) {
    const file = `.sherpa/approvers/${basename(path)}`;
    const text = readFileSync(path, "utf8");
    const v = (parse(text) ?? {}) as ApproversVersion;
    if (basename(path) !== `${String(i + 1).padStart(4, "0")}.yaml` || v.version !== i + 1) {
      problems.push(`${file} is not version ${i + 1} of the chain`);
      break;
    }
    problems.push(...shapeProblems(v, file));
    const signers = before ? before.version.people : v.people;
    const signer = signers?.find((p) => p.id === v.signedBy);
    if (!signer || !signer.roles.includes("owner")) problems.push(`${file} is signed by ${v.signedBy}, who is not an owner ${before ? "in the version before it" : "it lists"}`);
    else if (!verify(signedPart(v), v.signature ?? "", NAMESPACES.approvers, signer.key)) problems.push(`${file}: the signature of ${v.signedBy} does not hold`);
    const expected = before ? sha256(before.text) : null;
    if (v.previous !== expected) problems.push(`${file} does not follow the version before it`);
    if (i === 0) first = sha256(text);
    before = { version: v, text };
  }
  if (first && !loadSettings().trustedRoots?.includes(first)) problems.push(`the first version of the approvers file (${first}) is not a root you trust; check who it lists, then run "sherpa approvers trust"`);
  return { people: problems.length === 0 ? before!.version.people : [], ...(first ? { root: first } : {}), problems, versions: files.length };
}

/**
 * Writes the next version of the chain, signed with the key given. For the first version the signer must be an owner it
 * lists; after that, an owner of the current version. Gives the path written.
 */
export function signApprovers(root: string, people: Person[], key: string): { path: string; version: number; root?: string } {
  const files = listFiles(approversDir(root), ".yaml");
  const publicKey = readFileSync(key.endsWith(".pub") ? key : `${key}.pub`, "utf8");
  const mine = fingerprintOf(publicKey);
  let previous: string | null = null;
  let signers = people;
  if (files.length > 0) {
    const current = loadApprovers(root);
    if (current.problems.length > 0) throw new Error(`the approvers chain does not hold, so nobody can change it: ${current.problems.join("; ")}`);
    previous = sha256(readFileSync(files.at(-1)!, "utf8"));
    signers = current.people;
  }
  const signer = signers.find((p) => fingerprintOf(p.key) === mine);
  if (!signer || !signer.roles.includes("owner")) throw new Error(files.length === 0 ? "the first approvers file is signed by an owner it lists, and your key is not one" : "only an owner of the current approvers file can sign a new one, and your key is not one");
  const version: Omit<ApproversVersion, "signature"> = { version: files.length + 1, previous, people, signedBy: signer.id };
  const problems = shapeProblems({ ...version, signature: "" }, "the new version");
  if (problems.length > 0) throw new Error(problems.join("; "));
  const signature = sign(signedPart({ ...version, signature: "" }), NAMESPACES.approvers, key);
  const path = join(approversDir(root), `${String(version.version).padStart(4, "0")}.yaml`);
  writeText(path, `# Who may approve, and as what. Version ${version.version}, signed by ${signer.name}. Written by "sherpa approvers sign"; never edited by hand.\n${stringify({ ...version, signature }, { lineWidth: 0 })}`);
  return { path, version: version.version, ...(files.length === 0 ? { root: sha256(readFileSync(path, "utf8")) } : {}) };
}

/** The person a key belongs to in a trusted chain. */
export function personOfKey(approvers: Approvers, key: string): Person | undefined {
  const publicKey = readFileSync(key.endsWith(".pub") ? key : `${key}.pub`, "utf8");
  const mine = fingerprintOf(publicKey);
  return approvers.people.find((p) => fingerprintOf(p.key) === mine);
}

/**
 * The roles that may give an approval. G1 and the G0 baseline: an owner. G2: an owner; for a port, also its port owner.
 * G3: an owner or the platform expert of the target; for a port, also its port owner.
 */
export function rolesFor(gate: string, artifact: string, portOf?: string): Role[] {
  if (gate === "G3") {
    const [ir, target] = artifact.split("@");
    return ["owner", `platform-expert:${target}`, ...(portOf ? [`port-owner:${ir}` as Role] : [])];
  }
  if (gate === "G2") return ["owner", ...(portOf ? [`port-owner:${artifact}` as Role] : [])];
  return ["owner"];
}

/**
 * The roles that may give an approval at a gate. As `rolesFor`, except that the G2 approval of a port, the exception packet of
 * an L4 port, is signed only by its port owner: who writes its modules (0080). An owner who writes them holds that role too.
 */
export function approvalRolesFor(gate: string, artifact: string, portOf?: string): Role[] {
  if (gate === "G2" && portOf) return [`port-owner:${artifact}`];
  return rolesFor(gate, artifact, portOf);
}

export function hasRole(person: Person, allowed: readonly Role[]): boolean {
  return person.roles.some((r) => allowed.includes(r));
}

export function existsApprovers(root: string): boolean {
  return existsSync(join(approversDir(root), "0001.yaml"));
}
