import { existsSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parse, stringify } from "yaml";
import { approvalRolesFor, hasRole, loadApprovers, personOfKey, type Approvers } from "../approvers.js";
import { NAMESPACES, canonical, fingerprintOf, sign, verify } from "../signing.js";
import { Paths, listFiles, readYaml, writeText, writeYaml } from "../store.js";
import { hashOf, sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";

export interface Approval {
  id: string;
  gate: string;
  artifact: string;
  artifactHash: string;
  packetHash: string;
  /** The id of the person in the approvers file whose key signed; in a record made before M6a, the name given. */
  by: string;
  at: string;
  packet: Obj;
  /** For G2: how long the decision log was and what it held, to notice later that an old entry was edited. */
  decisions?: { log: string; count: number; hash: string };
  /** The fingerprint of the key that signed, and the signature. Absent only in records made before M6a. */
  signer?: string;
  signature?: string;
}

/** What a person signs when they approve: the gate, the artifact and the two hashes, who and when. Not the packet itself: its hash. */
export function signedPart(a: Pick<Approval, "gate" | "artifact" | "artifactHash" | "packetHash" | "by" | "at">): string {
  return canonical({ gate: a.gate, artifact: a.artifact, artifactHash: a.artifactHash, packetHash: a.packetHash, by: a.by, at: a.at });
}

export function loadApprovals(root: string): Approval[] {
  return listFiles(new Paths(root).approvals(), ".yaml").flatMap((path) => {
    const loaded = readYaml(root, path, "approval.schema.json");
    return loaded && loaded.diagnostics.length === 0 && loaded.data["id"] === basename(path, ".yaml") ? [loaded.data as unknown as Approval] : [];
  });
}

/** Records made before M6a that an owner ratified once, by the hash of their text: accepted as they are, and only they. */
export interface Ratification {
  records: { id: string; hash: string }[];
  baseline?: string;
  by: string;
  at: string;
  signer: string;
  signature: string;
}

export function ratificationPath(root: string): string {
  return join(new Paths(root).dir, "ratified.yaml");
}

function ratifiedPart(r: Pick<Ratification, "records" | "baseline" | "by" | "at">): string {
  return canonical({ records: r.records, baseline: r.baseline ?? null, by: r.by, at: r.at });
}

/** The ratification, when its signer is an owner of the trusted approvers file and the signature holds. */
export function loadRatification(root: string, approvers: Approvers = loadApprovers(root)): Ratification | undefined {
  const path = ratificationPath(root);
  if (!existsSync(path)) return undefined;
  const r = parse(readFileSync(path, "utf8")) as Ratification;
  const person = approvers.people.find((p) => p.id === r.by);
  if (!person || !person.roles.includes("owner") || fingerprintOf(person.key) !== r.signer) return undefined;
  return verify(ratifiedPart(r), r.signature, NAMESPACES.ratification, person.key) ? r : undefined;
}

/** Why an approval record does not count, or nothing when it does. */
export function approvalProblem(root: string, a: Approval, approvers: Approvers, ratified: Ratification | undefined): string | undefined {
  if (hashOf(a.packet) !== a.packetHash) return "the packet in the record is not the packet it names";
  if (a.signature === undefined) {
    const text = readFileSync(join(new Paths(root).approvals(), `${a.id}.yaml`), "utf8");
    return ratified?.records.some((r) => r.id === a.id && r.hash === sha256(text)) ? undefined : "it is not signed, and no owner ratified it";
  }
  if (approvers.problems.length > 0) return `the approvers file is not trusted: ${approvers.problems[0]}`;
  const person = approvers.people.find((p) => p.id === a.by);
  if (!person) return `${a.by} is not in the approvers file`;
  if (fingerprintOf(person.key) !== a.signer) return `the key that signed is not ${a.by}'s`;
  const portOf = portIn(root, a.gate, a.artifact);
  const allowed = approvalRolesFor(a.gate, a.artifact, portOf);
  if (!hasRole(person, allowed)) return `${a.by} has none of the roles that may approve ${a.gate} on ${a.artifact}: ${allowed.join(", ")}`;
  if (!verify(signedPart(a), a.signature, NAMESPACES.approval, person.key)) return "the signature does not hold";
  return undefined;
}

function portIn(root: string, gate: string, artifact: string): string | undefined {
  if (gate !== "G2" && gate !== "G3") return undefined;
  const id = artifact.split("@")[0]!;
  return Workspace.load(root).file(id)?.kind === "port" ? id : undefined;
}

/**
 * The approval of exactly this artifact and exactly this packet, if a person gave one: signed by a key in the trusted approvers
 * file with a role that may approve this gate, or made before M6a and ratified by an owner. An approval of other content is not
 * an approval of this.
 */
export function findApproval(root: string, gate: string, artifact: string, artifactHash: string, packet?: Obj): Approval | undefined {
  return approvalLookup(root)(gate, artifact, artifactHash, packet).approval;
}

/**
 * The approval that counts for each artifact a caller asks about, with the records loaded once (S0-09, S-12): the one predicate
 * of `findApproval`, for whoever tells a client what is approved. `recorded` names a record of exactly this content that does
 * not count (unsigned and not ratified, a key or role that does not hold), so that nothing silently disappears.
 */
export function approvalLookup(root: string): (gate: string, artifact: string, artifactHash: string, packet?: Obj) => { approval?: Approval; recorded?: string } {
  const all = loadApprovals(root);
  const holds = approvalHolds(root);
  return (gate, artifact, artifactHash, packet) => {
    const packetHash = packet ? hashOf(packet) : undefined;
    const candidates = all.filter((a) => a.gate === gate && a.artifact === artifact && a.artifactHash === artifactHash && (packetHash === undefined || a.packetHash === packetHash));
    if (candidates.length === 0) return {};
    const approval = candidates.find(holds);
    return approval ? { approval } : { recorded: candidates[0]!.id };
  };
}

/** Whether a record counts as a person's approval of what it names, with the approvers file and ratification loaded once. */
export function approvalHolds(root: string): (a: Approval) => boolean {
  let trust: { approvers: Approvers; ratified: Ratification | undefined } | undefined;
  return (a) => {
    if (!trust) {
      const approvers = loadApprovers(root);
      trust = { approvers, ratified: loadRatification(root, approvers) };
    }
    return approvalProblem(root, a, trust.approvers, trust.ratified) === undefined;
  };
}

/** A policy names itself `policy@<version>`; only the engine's freeze writes its record, never a person's approval. */
export const POLICY = /^policy@/;

/**
 * Records a person's approval, signed with their key on this machine. The key must belong to a person of the trusted approvers
 * file with a role that may approve this gate.
 */
export function recordApproval(root: string, gate: string, artifact: string, artifactHash: string, packet: Obj, key: string, now: Date, decisions?: Approval["decisions"]): Approval {
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can approve while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person) throw new Error(`the key ${key} is not in the approvers file`);
  const allowed = approvalRolesFor(gate, artifact, portIn(root, gate, artifact));
  if (!hasRole(person, allowed)) throw new Error(`${person.name} has none of the roles that may approve ${gate} on ${artifact}: ${allowed.join(", ")}`);
  const packetHash = hashOf(packet);
  const id = `${gate}-${artifact}-${packetHash.slice(7, 19)}`;
  const base = { gate, artifact, artifactHash, packetHash, by: person.id, at: now.toISOString() };
  const signature = sign(signedPart(base), NAMESPACES.approval, key);
  const approval: Approval = { id, ...base, packet, ...(decisions ? { decisions } : {}), signer: fingerprintOf(person.key), signature };
  writeYaml(`${new Paths(root).approvals()}/${id}.yaml`, approval, "Approval record, signed. Bound to the hashes it names; a change to the artifact or to what was shown voids it.");
  return approval;
}

/**
 * Ratifies once the records made before M6a: every approval record with no signature, and the G0 baseline, by the hash of their
 * text as they are now. Signed by an owner. A record changed afterwards no longer counts.
 */
export function ratify(root: string, key: string, now: Date, baselineText?: string): Ratification {
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can ratify while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person || !person.roles.includes("owner")) throw new Error("only an owner ratifies, and your key is not one");
  if (existsSync(ratificationPath(root))) throw new Error("the records made before M6a were already ratified; a ratification is given once");
  const records = loadApprovals(root)
    .filter((a) => a.signature === undefined)
    .map((a) => ({ id: a.id, hash: sha256(readFileSync(join(new Paths(root).approvals(), `${a.id}.yaml`), "utf8")) }));
  const base = { records, ...(baselineText !== undefined ? { baseline: sha256(baselineText) } : {}), by: person.id, at: now.toISOString() };
  const signature = sign(ratifiedPart(base), NAMESPACES.ratification, key);
  const r: Ratification = { ...base, signer: fingerprintOf(person.key), signature };
  writeText(ratificationPath(root), `# The approvals made before M6a, accepted once by an owner, by the hash of their text. Written by "sherpa approvals ratify".\n${stringify(r, { lineWidth: 0 })}`);
  return r;
}
