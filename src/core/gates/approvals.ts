import { existsSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parse, stringify } from "yaml";
import { loadApprovers, personOfKey, type Approvers } from "../approvers.js";
import { NAMESPACES, canonical, fingerprintOf, gitAuthor, keySource, sign, signingMode, verify } from "../signing.js";
import { Paths, listFiles, readYaml, writeText, writeYaml } from "../store.js";
import { hashOf, sha256, type Obj, compareText } from "../util.js";

export interface Approval {
  id: string;
  gate: string;
  artifact: string;
  artifactHash: string;
  packetHash: string;
  /** Who approved: the git author when the project does not sign; the id of the person whose key signed when it does (0179). */
  by: string;
  /** The git author, `name <email>`, of an approval the project did not sign. */
  author?: string;
  /** Where the key came from, when signed: the one passed or the one of the person's settings. */
  keySource?: "given" | "settings";
  at: string;
  packet: Obj;
  /** For G2: how long the decision log was and what it held, to notice later that an old entry was edited. */
  decisions?: { log: string; count: number; hash: string };
  /** For a green light (0183): the IR versions it freezes, each with the hash it was shown with. */
  irs?: GreenLit[];
  /** For a green light: the brief the flow confirmed, when it has one. */
  brief?: { id: string; hash: string };
  /** For a green light: the targets whose code it lets the engine write. */
  targets?: string[];
  /** The fingerprint of the key that signed, and the signature. Absent only in records made before M6a. */
  signer?: string;
  signature?: string;
}

/** An IR version a green light freezes, with the hash of its content as shown (0183). */
export interface GreenLit {
  ir: string;
  version: string;
  hash: string;
}

/** The gate of a flow's green light (0183): the one approval a flow asks of a person. */
export const GREEN_LIGHT = "GL";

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

/** Records made before M6a that a person ratified once, by the hash of their text: accepted as they are, and only they. */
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

/** The ratification, when its signer is a person of the trusted approvers file and the signature holds. */
export function loadRatification(root: string, approvers: Approvers = loadApprovers(root)): Ratification | undefined {
  const path = ratificationPath(root);
  if (!existsSync(path)) return undefined;
  const r = parse(readFileSync(path, "utf8")) as Ratification;
  const person = approvers.people.find((p) => p.id === r.by);
  if (!person || fingerprintOf(person.key) !== r.signer) return undefined;
  return verify(ratifiedPart(r), r.signature, NAMESPACES.ratification, person.key) ? r : undefined;
}

/** Why an approval record does not count, or nothing when it does. */
export function approvalProblem(root: string, a: Approval, approvers: Approvers, ratified: Ratification | undefined): string | undefined {
  if (hashOf(a.packet) !== a.packetHash) return "the packet in the record is not the packet it names";
  // A project that does not sign (0179): the record is bound to the packet shown, and git review judges who made it.
  if (approvers.signing === "none") return undefined;
  if (a.signature === undefined) {
    const text = readFileSync(join(new Paths(root).approvals(), `${a.id}.yaml`), "utf8");
    return ratified?.records.some((r) => r.id === a.id && r.hash === sha256(text)) ? undefined : "it is not signed, and nobody ratified it";
  }
  if (approvers.problems.length > 0) return `the approvers file is not trusted: ${approvers.problems[0]}`;
  const person = approvers.people.find((p) => p.id === a.by);
  if (!person) return `${a.by} is not in the approvers file`;
  if (fingerprintOf(person.key) !== a.signer) return `the key that signed is not ${a.by}'s`;
  if (!verify(signedPart(a), a.signature, NAMESPACES.approval, person.key)) return "the signature does not hold";
  return undefined;
}

/**
 * The approval of exactly this artifact and exactly this packet, if a person gave one: signed by a key in the trusted approvers
 * file, or made before M6a and ratified. An approval of other content is not
 * an approval of this.
 */
export function findApproval(root: string, gate: string, artifact: string, artifactHash: string, packet?: Obj): Approval | undefined {
  return approvalLookup(root)(gate, artifact, artifactHash, packet).approval;
}

/**
 * The approval that counts for each artifact a caller asks about, with the records loaded once (S0-09, S-12): the one predicate
 * of `findApproval`, for whoever tells a client what is approved. `recorded` names a record of exactly this content that does
 * not count (unsigned and not ratified, a key that does not hold), so that nothing silently disappears.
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

/**
 * The green light that covers this IR content, if a person gave one that counts (0183): G2's last layer, and the freeze, read it.
 * Every record is loaded once per lookup.
 */
export function greenLightLookup(root: string): (ir: string, hash: string) => Approval | undefined {
  const all = loadApprovals(root).filter((a) => a.gate === GREEN_LIGHT);
  const holds = approvalHolds(root);
  return (ir, hash) => all.find((a) => (a.irs ?? []).some((x) => x.ir === ir && x.hash === hash) && holds(a));
}

export function findGreenLight(root: string, ir: string, hash: string): Approval | undefined {
  return greenLightLookup(root)(ir, hash);
}

/** The green lights of a flow, oldest first: `GL-<flow>-<n>`, one per attempt (T1). */
export function greenLightsOf(root: string, change: string): Approval[] {
  return loadApprovals(root)
    .filter((a) => a.gate === GREEN_LIGHT && a.artifact === change)
    .sort((a, b) => compareText(a.at, b.at));
}

/** A policy names itself `policy@<version>`; only the engine's freeze writes its record, never a person's approval. */
export const POLICY = /^policy@/;

/**
 * Records a flow's green light (0183): the person's one approval, of the packet shown, naming what it freezes. Its ID counts the
 * flow's attempts: a failure after a green light asks for a new one (T1).
 */
export function recordGreenLight(root: string, change: string, packet: Obj, what: { irs: GreenLit[]; targets: string[]; brief?: { id: string; hash: string }; decisions?: Approval["decisions"] }, key: string | undefined, now: Date): Approval {
  return recordApproval(root, GREEN_LIGHT, change, hashOf({ irs: what.irs, targets: what.targets }), packet, key, now, { id: nextGreenLight(root, change), irs: what.irs, targets: what.targets, ...(what.brief ? { brief: what.brief } : {}), ...(what.decisions ? { decisions: what.decisions } : {}) });
}

/** The ID the next green light of a flow will have: a staging names it in the copy it throws away. */
export function nextGreenLight(root: string, change: string): string {
  return `${GREEN_LIGHT}-${change}-${greenLightsOf(root, change).length + 1}`;
}

/**
 * Records a person's approval of the packet shown. When the project does not sign (0179), a record with the git author; with
 * `signing: ssh`, signed with a key of a person of the trusted approvers file. Any person may approve any gate (P-C, 0178).
 */
export function recordApproval(root: string, gate: string, artifact: string, artifactHash: string, packet: Obj, key: string | undefined, now: Date, extra: Pick<Approval, "decisions" | "irs" | "brief" | "targets"> & { id?: string } = {}): Approval {
  const packetHash = hashOf(packet);
  const { id: given, ...more } = extra;
  const id = given ?? `${gate}-${artifact}-${packetHash.slice(7, 19)}`;
  if (signingMode(root) === "none") {
    const author = gitAuthor(root);
    const approval: Approval = { id, gate, artifact, artifactHash, packetHash, by: author.name, author: `${author.name} <${author.email}>`, at: now.toISOString(), packet, ...more };
    writeYaml(`${new Paths(root).approvals()}/${id}.yaml`, approval, "Approval record. Bound to the hashes it names; a change to the artifact or to what was shown voids it.");
    return approval;
  }
  if (key === undefined) throw new Error("this project signs its acts (signing: ssh), and no key was given");
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can approve while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person) throw new Error(`the key ${key} is not in the approvers file`);
  const base = { gate, artifact, artifactHash, packetHash, by: person.id, at: now.toISOString() };
  const signature = sign(signedPart(base), NAMESPACES.approval, key);
  const approval: Approval = { id, ...base, packet, ...more, signer: fingerprintOf(person.key), signature, keySource: keySource(key) };
  writeYaml(`${new Paths(root).approvals()}/${id}.yaml`, approval, "Approval record, signed. Bound to the hashes it names; a change to the artifact or to what was shown voids it.");
  return approval;
}

/**
 * Ratifies once the records made before M6a: every approval record with no signature, and the G0 baseline, by the hash of their
 * text as they are now. Signed by any person of the approvers file. A record changed afterwards no longer counts.
 */
export function ratify(root: string, key: string, now: Date, baselineText?: string): Ratification {
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can ratify while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person) throw new Error("only a person of the approvers file ratifies, and your key is not in it");
  if (existsSync(ratificationPath(root))) throw new Error("the records made before M6a were already ratified; a ratification is given once");
  const records = loadApprovals(root)
    .filter((a) => a.signature === undefined)
    .map((a) => ({ id: a.id, hash: sha256(readFileSync(join(new Paths(root).approvals(), `${a.id}.yaml`), "utf8")) }));
  const base = { records, ...(baselineText !== undefined ? { baseline: sha256(baselineText) } : {}), by: person.id, at: now.toISOString() };
  const signature = sign(ratifiedPart(base), NAMESPACES.ratification, key);
  const r: Ratification = { ...base, signer: fingerprintOf(person.key), signature };
  writeText(ratificationPath(root), `# The approvals made before M6a, accepted once by a person, by the hash of their text. Written by "sherpa approvals ratify".\n${stringify(r, { lineWidth: 0 })}`);
  return r;
}
