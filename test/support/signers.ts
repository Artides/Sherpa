import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as api from "../../src/core/api.js";
import type { Person } from "../../src/core/approvers.js";
import { sha256 } from "../../src/core/util.js";
import { recordGreenLight } from "../../src/core/gates/approvals.js";
import { decisionsMark, freezeIr } from "../../src/core/gates/freeze.js";
import { recordVerdict } from "../../src/core/gates/verdicts.js";
import { irHash } from "../../src/core/ir/link.js";
import { signingMode } from "../../src/core/signing.js";
import { loadBrief } from "../../src/core/spec/brief.js";
import { Workspace } from "../../src/core/workspace.js";
import { checkWaiting } from "../../src/core/questions.js";
import { clockNow as NOW_OF_TESTS } from "../../src/core/clock.js";

/**
 * Two test people with keys made for this run, never a person's real key: the sample developer and a reviewer. Either may give
 * any act (no roles: P-C, 0178); the keys matter only in a copy that signs (`signing: ssh`, 0179).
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
/** Who writes the pilot's StepSensor modules; a person like any other (no roles: P-C, 0178). */
export const PORT_OWNER = keyOf("steps-port-owner");

export const PEOPLE: Person[] = [
  { id: "sample-developer", name: "Sample Developer", key: readFileSync(`${OWNER}.pub`, "utf8").trim() },
  { id: "android-reviewer", name: "Android Reviewer", key: readFileSync(`${REVIEWER}.pub`, "utf8").trim() },
];

/** Writes the people as a proposal file, for `approvers sign`. */
export function proposal(people: Person[] = PEOPLE): string {
  const path = join(mkdtempSync(join(DIR, "proposal-")), "people.yaml");
  writeFileSync(path, JSON.stringify(people));
  return path;
}

/**
 * Makes a project sign its acts (`signing: ssh`, 0179), signs its first approvers file with the developer's key and trusts its
 * root, as the developer would on their machine.
 */
export function signedProject(root: string): void {
  api.signingOn(root);
  api.approversSign(root, proposal(), OWNER);
  api.approversTrust(root);
}

/** The approvers file signed and trusted, and what the sample holds unsigned (its green lights, its G0 baseline) ratified by the owner. */
export function ratifiedProject(root: string): void {
  signedProject(root);
  api.approvalsRatify(root, OWNER);
}

/** The flow a test's records name when it sets a state up without driving a flow: `GL-test-<n>`. */
export const TEST_FLOW = "test";

/**
 * Sets up what a flow would have recorded at a gate, for a test that is about the gate and not about the flow (0183: nothing
 * outside a flow approves). G1: the brief confirmed (a green light naming the brief). G2: a green light naming the IR as it is.
 * G3: G3's program verdict on the code as it is, under a green light. G5: the person's approval of the release, as the protocol
 * gives it. Returns the gate's result after it, and the record made.
 */
export async function approveAs(session: api.Session, gate: string, artifact: string, key: string = OWNER) {
  if (gate === "G5") {
    const { packetHash } = await api.gatePacket(session, gate, artifact);
    return api.gateApprove(session, gate, artifact, packetHash ?? "sha256:none", key);
  }
  const ctx = await api.contextOf(session);
  const now = ctx.now();
  const signing = signingMode(session.root) === "ssh" ? key : undefined;
  if (gate === "G1") {
    // A brief is confirmed once G1's programs reached its packet, as a flow asks for it.
    // Through the API, which logs each run of the gate, as the old approve did: metrics count them.
    const shown = await api.gatePacket(session, gate, artifact);
    if (!shown.packet) return { result: shown.result, approval: undefined };
    const brief = loadBrief(session.root, artifact)!;
    const lit = recordGreenLight(session.root, TEST_FLOW, { confirmed: artifact, hash: brief.hash }, { irs: [], targets: [], brief: { id: artifact, hash: brief.hash } }, signing, now);
    return { result: await api.gateRun(session, gate, artifact), approval: lit };
  }
  if (gate === "G2") {
    const file = Workspace.load(session.root).file(artifact)!;
    const { result, packet } = await api.gatePacket(session, gate, artifact);
    // A green light is asked once G2 waits only for it, as a flow stages it.
    if (!packet) return { result, approval: undefined };
    const decisions = decisionsMark(session.root, artifact);
    const lit = recordGreenLight(session.root, TEST_FLOW, packet, { irs: [{ ir: artifact, version: file.version, hash: irHash(file.data) }], targets: [], ...(decisions ? { decisions } : {}) }, signing, now);
    return { result: await api.gateRun(session, gate, artifact), approval: lit };
  }
  const { result, packetHash } = await api.gatePacket(session, gate, artifact);
  if (result.status !== "pass" || !packetHash) return { result, approval: undefined };
  const verdict = recordVerdict(session.root, { artifact, codeHash: result.artifactHash, packetHash, greenLight: `GL-${TEST_FLOW}-0`, change: TEST_FLOW, at: now.toISOString() });
  return { result: await api.gateRun(session, gate, artifact), approval: verdict };
}

/** Freezes an IR as a flow's green light does, after `approveAs(..., "G2", ...)`: there is no `ir.freeze` any more (0183). */
export async function freezeAs(session: api.Session, ir: string) {
  // As a green light, a freeze does not go on while a question on the IR waits or is parked (0053).
  checkWaiting(session.root, ir, session.now?.() ?? NOW_OF_TESTS());
  return freezeIr(await api.contextOf(session), ir);
}

export const rootHash = (root: string) => sha256(readFileSync(join(root, ".sherpa/approvers/0001.yaml"), "utf8"));
