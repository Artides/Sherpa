import type { Diagnostic } from "../diagnostics.js";
import type { Exec } from "../generate/adapter.js";
import type { ModelRunner } from "../model/runner.js";
import type { Obj } from "../util.js";
import type { Finding } from "./findings.js";

export type GateStatus = "pass" | "fail" | "needs-human";

export interface LayerResult {
  layer: number;
  name: string;
  /** stub: the layer is not built yet and says so. */
  status: GateStatus | "stub";
  diagnostics: Diagnostic[];
  findings: Finding[];
  note?: string;
}

export interface GateResult {
  gate: string;
  artifact: string;
  artifactHash: string;
  status: GateStatus;
  /** The layers that ran, in order. A gate stops at the first layer that does not pass. */
  layers: LayerResult[];
  /** What the approver is shown. */
  packet?: Obj;
  approval?: string;
  /** For G2: what the policy's verdict reads that the layers do not keep (0057). Not shown to the approver. */
  signals?: { downgraded: string[]; assumed: string[]; mutation?: { score: number; survivors: (string | number)[][] } };
}

export interface GateContext {
  root: string;
  /** Absent when only the deterministic layers can run. */
  runner?: ModelRunner;
  now: () => Date;
  /** Runs the build and test programs of a pack. Replaced in tests. */
  exec?: Exec;
}

export function gateOf(gate: string, artifact: string, artifactHash: string, layers: LayerResult[], packet?: Obj, approval?: string): GateResult {
  const last = layers.at(-1);
  const status: GateStatus = !last || last.status === "pass" || last.status === "stub" ? "pass" : last.status;
  return { gate, artifact, artifactHash, status, layers, ...(packet ? { packet } : {}), ...(approval ? { approval } : {}) };
}
