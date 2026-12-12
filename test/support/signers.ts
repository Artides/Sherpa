import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as api from "../../src/core/api.js";
import type { Person } from "../../src/core/approvers.js";
import { sha256 } from "../../src/core/util.js";

/**
 * Two test people with keys made for this run, never a person's real key: the sample developer, who owns the project and is
 * the platform expert of both targets and the port owner of the sample's store, and a reviewer who is only the platform expert of Android.
 * Their settings live in a folder of this run (`SHERPA_HOME`), so no test reads or writes the settings of whoever runs it.
 */
const DIR = mkdtempSync(join(tmpdir(), "sherpa-keys-"));
process.env["SHERPA_HOME"] = join(DIR, "home");

function keyOf(name: string): string {
  const path = join(DIR, name);
  if (!existsSync(path)) execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", name, "-f", path]);
  return path;
}

export const OWNER = keyOf("sample-developer");
export const REVIEWER = keyOf("android-reviewer");
export const STRANGER = keyOf("stranger");
/** Who writes the pilot's StepSensor modules: the port owner of steps.step-sensor, and nothing else (0080). */
export const PORT_OWNER = keyOf("steps-port-owner");

export const PEOPLE: Person[] = [
  { id: "sample-developer", name: "Sample Developer", key: readFileSync(`${OWNER}.pub`, "utf8").trim(), roles: ["owner", "platform-expert:ios", "platform-expert:android", "port-owner:notes.note-store"] },
  { id: "android-reviewer", name: "Android Reviewer", key: readFileSync(`${REVIEWER}.pub`, "utf8").trim(), roles: ["platform-expert:android"] },
];

/** Writes the people as a proposal file, for `approvers sign`. */
export function proposal(people: Person[] = PEOPLE): string {
  const path = join(mkdtempSync(join(DIR, "proposal-")), "people.yaml");
  writeFileSync(path, JSON.stringify(people));
  return path;
}

/** Signs the first approvers file of a project with the owner's key and trusts its root, as the owner would on their machine. */
export function signedProject(root: string): void {
  api.approversSign(root, proposal(), OWNER);
  api.approversTrust(root);
}

/** The approvers file signed and trusted, and what the sample holds from before M6a (its G0 baseline) ratified by the owner. */
export function ratifiedProject(root: string): void {
  signedProject(root);
  api.approvalsRatify(root, OWNER);
}

/** Approves at a gate as a person would: reads the packet, then approves that packet by its hash, signed with the key. */
export async function approveAs(session: api.Session, gate: string, artifact: string, key: string = OWNER) {
  const { packetHash } = await api.gatePacket(session, gate, artifact);
  if (!packetHash) return api.gateApprove(session, gate, artifact, "sha256:none", key);
  return api.gateApprove(session, gate, artifact, packetHash, key);
}

export const rootHash = (root: string) => sha256(readFileSync(join(root, ".sherpa/approvers/0001.yaml"), "utf8"));
