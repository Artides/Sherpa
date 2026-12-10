import { basename } from "node:path";
import { Paths, listFiles, readYaml, writeYaml } from "../store.js";
import { hashOf, type Obj } from "../util.js";

export interface Approval {
  id: string;
  gate: string;
  artifact: string;
  artifactHash: string;
  packetHash: string;
  by: string;
  at: string;
  packet: Obj;
  /** For G2: how long the decision log was and what it held, to notice later that an old entry was edited. */
  decisions?: { log: string; count: number; hash: string };
}

export function loadApprovals(root: string): Approval[] {
  return listFiles(new Paths(root).approvals(), ".yaml").flatMap((path) => {
    const loaded = readYaml(root, path, "approval.schema.json");
    return loaded && loaded.diagnostics.length === 0 && loaded.data["id"] === basename(path, ".yaml") ? [loaded.data as unknown as Approval] : [];
  });
}

/**
 * The approval of exactly this artifact and exactly this packet, if a person gave one.
 * An approval of other content is not an approval of this.
 */
export function findApproval(root: string, gate: string, artifact: string, artifactHash: string, packet?: Obj): Approval | undefined {
  const packetHash = packet ? hashOf(packet) : undefined;
  return loadApprovals(root).find((a) => a.gate === gate && a.artifact === artifact && a.artifactHash === artifactHash && (packetHash === undefined || a.packetHash === packetHash) && hashOf(a.packet) === a.packetHash);
}

export function recordApproval(root: string, gate: string, artifact: string, artifactHash: string, packet: Obj, by: string, now: Date, decisions?: Approval["decisions"]): Approval {
  if (by.trim() === "") throw new Error("an approval names who gives it");
  const packetHash = hashOf(packet);
  const id = `${gate}-${artifact}-${packetHash.slice(7, 19)}`;
  const approval: Approval = { id, gate, artifact, artifactHash, packetHash, by, at: now.toISOString(), packet, ...(decisions ? { decisions } : {}) };
  writeYaml(`${new Paths(root).approvals()}/${id}.yaml`, approval, "Approval record. Bound to the hashes it names; a change to the artifact or to what was shown voids it.");
  return approval;
}
