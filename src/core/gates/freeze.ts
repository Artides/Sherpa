import { Refused } from "../refused.js";
import { applyAndRecord, record } from "../ir/operations.js";
import { locksOf } from "../spec/scenarios.js";
import { loadVerdict, policyInputs, policyVerdict, writeVerdict } from "../policy.js";
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { computeOracles } from "../interpreter/oracle.js";
import { irHash } from "../ir/link.js";
import { bumped, impactOf, type Impact, type Level } from "../ir/version.js";
import { graphProblems, projectDependencies, projectFile } from "../projections/graph.js";
import { toMarkdown } from "../projections/markdown.js";
import { toMermaid } from "../projections/mermaid.js";
import { loadLog, logMark } from "../spec/decisions.js";
import { loadBrief } from "../spec/brief.js";
import { Paths, writeText, writeYaml } from "../store.js";
import { asArray, hashOf, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { freezeBlocked } from "../backport/change.js";
import { recordApproval, type Approval } from "./approvals.js";
import { runG1 } from "./g1.js";
import { runG3 } from "./g3.js";
import { runG4 } from "./g4.js";
import { runG5 } from "./g5.js";
import { runG2 } from "./g2.js";
import type { GateContext, GateResult } from "./gate.js";

export function runGate(ctx: GateContext, gate: string, artifact: string): Promise<GateResult> {
  if (gate === "G1") return runG1(ctx, artifact, 2);
  if (gate === "G2") return runG2(ctx, artifact);
  if (gate === "G3") {
    const [ir, target] = artifact.split("@");
    if (!ir || !target) throw new Error(`G3 runs on an IR and a target, written <ir>@<target>; got ${artifact}`);
    return runG3(ctx, ir, target);
  }
  if (gate === "G4") return runG4(ctx, artifact);
  // G5, the release of an app on one target (M16, 0147): <composition>@<target>[:<env>].
  if (gate === "G5") {
    if (!artifact.includes("@")) throw new Error(`G5 runs on a composition and a target, written <composition>@<target>; got ${artifact}`);
    return runG5(ctx, artifact);
  }
  throw new Error(`there is no gate ${gate} to run on an artifact; G1, G2, G3, G4 and G5 are. G0 runs with sherpa eval`);
}

/**
 * What a gate shows of an artifact: its packet and the packet's hash, once its programs reached it (G1's brief to confirm, G2's
 * behavior, G3's evidence, G5's release), or nothing when the gate stopped before it.
 */
export async function packetOf(ctx: GateContext, gate: string, artifact: string): Promise<{ result: GateResult; packet?: Obj; packetHash?: string }> {
  const result = await runGate(ctx, gate, artifact);
  if (result.status === "fail" || !result.packet) return { result };
  return { result, packet: result.packet, packetHash: hashOf(result.packet) };
}

/**
 * Records a person's approval of a release at G5 (T1: the release keeps its act). It is given only when the gate has reached its
 * approval layer, and only of the packet the person was shown: the gate runs again, and a packet with another hash is refused.
 * The rest of the pipeline has one approval, a flow's green light (0183).
 */
export async function approve(ctx: GateContext, gate: string, artifact: string, packetHash: string, key: string | undefined): Promise<{ result: GateResult; approval?: Approval }> {
  if (gate !== "G5") throw new Refused("gate/flow-only", `gate/flow-only: ${gate} has no approval of its own; a flow's green light is the one approval before G5 (0183). Start a flow ("sherpa flow start")`);
  const { result, packet, packetHash: now } = await packetOf(ctx, gate, artifact);
  if (!packet || result.status === "pass") return { result };
  if (now !== packetHash) throw new Refused("packet/stale", `packet/stale: the packet of ${gate} on ${artifact} is ${now}, not ${packetHash}: what you were shown is not what the gate shows now. Run "sherpa gate packet" again`);
  const approval = recordApproval(ctx.root, gate, artifact, result.artifactHash, packet, key, ctx.now());
  return { result: await runGate(ctx, gate, artifact), approval };
}

/** The mark of an IR's decision log, kept with the green light that freezes it: an old entry edited afterwards is noticed. */
export function decisionsMark(root: string, irId: string): Approval["decisions"] | undefined {
  const file = Workspace.load(root).file(irId);
  const log = file?.data["log"] ? loadLog(root, file.data["log"]) : undefined;
  return log ? logMark(log) : undefined;
}

/** Writes the Markdown view of every IR file and the dependency diagram. A diagram with an orphan node or an unlabelled edge is refused. */
export function writeViews(root: string): { written: string[]; problems: string[] } {
  const ws = Workspace.load(root);
  const paths = new Paths(root);
  const written: string[] = [];
  const problems: string[] = [];
  for (const file of ws.files) {
    problems.push(...projectFile(file).flatMap(graphProblems));
    const path = paths.view(basename(file.path));
    writeText(path, toMarkdown(file));
    written.push(ws.rel(path));
  }
  const dependencies = projectDependencies(ws);
  problems.push(...graphProblems(dependencies));
  const path = join(paths.dir, "views", "dependencies.md");
  writeText(path, `<!-- Generated by sherpa. Do not edit: change the IR. -->\n\n# Dependencies\n\n\`\`\`mermaid\n${toMermaid(dependencies)}\n\`\`\`\n`);
  written.push(ws.rel(path));
  return { written, problems };
}

export interface Frozen {
  ir: string;
  version: string;
  hash: string;
  approval: string;
  files: string[];
}

/**
 * Freezes an IR file once G2 passes: records the version, the hash and the approval in the file, keeps an
 * immutable copy, and writes the acceptance scenarios and the test vectors, before any code exists.
 */
export async function freezeIr(ctx: GateContext, irId: string, by?: string): Promise<{ result: GateResult; frozen?: Frozen }> {
  // The draft of a change is frozen only by that change's Result (2.4, 4.3, S1-09): nothing is forced (0063).
  const blocked = freezeBlocked(ctx.root, irId, by);
  if (blocked) throw new Error(blocked);
  const result = await runG2(ctx, irId);
  if (result.status !== "pass" || !result.approval) return { result };
  const ws = Workspace.load(ctx.root);
  const file = ws.file(irId)!;
  const paths = new Paths(ctx.root);
  const hash = irHash(file.data);
  const oracles = computeOracles(ws, file);
  let text = file.source.text;
  // The policy's verdict, read on the draft as G2 passed it, written beside the approval: in shadow, it decides nothing (0057).
  const verdict = file.data["status"] !== "frozen" || !loadVerdict(ctx.root, irId, file.version) ? policyVerdict(policyInputs(ws, file, result), { approval: result.approval, at: ctx.now().toISOString() }) : undefined;
  if (file.data["status"] !== "frozen") {
    text = applyAndRecord(ctx.root, file.path, { kind: "set", by: "freeze", set: [{ path: ["status"], value: "frozen" }, { path: ["frozen"], value: { hash, approval: result.approval, at: ctx.now().toISOString() } }, ...(file.kind === "feature" ? locksOf(file) : [])] }, { at: ctx.now() });
    writeText(join(ctx.root, file.path), text);
  }
  const files = [file.path];
  const copy = paths.frozen(irId, file.version);
  writeText(copy, text);
  files.push(ws.rel(copy));
  const tests = paths.tests(irId, file.version);
  for (const [kind, bytes] of Object.entries(oracles)) {
    writeText(join(tests, `${kind}.json`), bytes);
    files.push(ws.rel(join(tests, `${kind}.json`)));
  }
  if (file.kind === "feature") {
    writeYaml(join(tests, "scenarios.yaml"), { ir: irId, version: file.version, irHash: hash, scenarios: asArray(file.data["scenarios"]) }, "Acceptance scenarios, frozen with their IR. Written by the engine.");
    files.push(ws.rel(join(tests, "scenarios.yaml")));
  }
  if (verdict) files.push(ws.rel(writeVerdict(ctx.root, verdict)));
  files.push(...writeViews(ctx.root).written);
  return { result, frozen: { ir: irId, version: file.version, hash, approval: result.approval, files } };
}

/**
 * Opens a new version of a frozen IR. The frozen version stays as it is; the working file becomes a draft
 * of the new version, and the impact report says what the change touches.
 */
/** The version of the IR format the engine writes; a file written at an earlier one keeps it until its next version (0104). */
export const IR_FORMAT = "0.2";

export function bumpIr(root: string, irId: string, level: Level): { version: string; impact: Impact; report: string } {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (file.data["status"] !== "frozen") throw new Error(`${irId} ${file.version} is a draft; a draft is changed in place, and only a frozen version is followed by a new one`);
  if (!(ws.frozen.get(irId) ?? []).some((c) => c.version === file.version)) throw new Error(`the frozen copy of ${irId} ${file.version} is missing; run "sherpa ir freeze ${irId}" again first`);
  const version = bumped(file.version, level);
  const impact = impactOf(ws, irId, file.version, version);
  writeText(join(root, file.path), applyAndRecord(root, file.path, { kind: "set", by: "bump", set: [{ path: ["sherpa"], value: IR_FORMAT }, { path: ["version"], value: version }, { path: ["status"], value: "draft" }], remove: [["frozen"]] }));
  const report = join(new Paths(root).dir, "reports", `impact-${irId}-${version}.yaml`);
  writeYaml(report, impact, "Impact report of a new version. Written by the engine.");
  return { version, impact, report: ws.rel(report) };
}

/**
 * Takes a draft back to its last frozen version (S1-14, OD-15): the frozen copy's bytes, written through a recorded operation,
 * so the chain of the file stays whole. A draft with no frozen version before it stays as it is; the answer says so.
 */
export function revertDraft(root: string, irId: string, now: Date): { ir: string; to?: string; kept?: string } {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file || file.data["status"] === "frozen") return { ir: irId };
  const last = ws.previousFrozen(irId, file.version);
  if (!last) return { ir: irId, kept: `${irId} ${file.version} has no frozen version before it: the draft stays` };
  const before = readFileSync(join(root, file.path), "utf8");
  const text = readFileSync(join(root, last.path), "utf8");
  record(root, file.path, before, text, { kind: "write", text }, { role: "engine", at: now });
  writeText(join(root, file.path), text);
  return { ir: irId, to: last.version };
}

export { loadBrief };
