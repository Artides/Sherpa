import { irHash } from "../ir/link.js";
import { isIgnored, isTerminal, statesOf } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { runScenarios, type StepRecord } from "./run.js";
import { ORACLE_VERSION } from "./walks.js";
import { contractCases, invariantVectors, type ContractCase, type InvariantVector } from "./samples.js";

export interface MachineVector {
  machine: string;
  state: string;
  event: string;
  /** The transitions tried in order; the first whose guard holds applies. Empty: the event is ignored. */
  outcomes: { transition: string; guard?: string; to: string }[];
}

export interface Vectors {
  /** The oracle version that computed them (walks.ts, ORACLE_VERSION). */
  oracle: string;
  ir: string;
  version: string;
  irHash: string;
  /** For a feature: what the core computed at every step of every scenario. */
  scenarios: { id: string; records: StepRecord[] }[];
  /** For a domain or a port: every pair of state and event of every machine. */
  machines: MachineVector[];
  /** For a domain: a valid value of every entity and value type. */
  samples?: Obj;
  /** For a domain: values on both sides of each invariant. */
  invariants?: InvariantVector[];
  /** For a port: the calls its contract is checked with. */
  cases?: ContractCase[];
}

function machineVectors(machine: Obj): MachineVector[] {
  const out: MachineVector[] = [];
  for (const state of asArray<Obj>(machine["states"])) {
    for (const event of asArray<Obj>(machine["events"])) {
      const ignored = isTerminal(machine, state["id"]) || isIgnored(machine, state["id"], event["id"]);
      const outcomes = ignored
        ? []
        : asArray<Obj>(machine["transitions"])
            .filter((t) => t["event"] === event["id"] && statesOf(t).includes(state["id"]))
            .map((t) => ({ transition: t["id"] as string, ...(t["guard"] !== undefined ? { guard: t["guard"] as string } : {}), to: t["to"] as string }));
      out.push({ machine: machine["id"], state: state["id"], event: event["id"], outcomes });
    }
  }
  return out;
}

/**
 * The test vectors of an IR: inputs paired with the outputs the core computed.
 * Throws when a scenario fails; vectors exist only for an IR whose scenarios pass.
 */
export function buildVectors(ws: Workspace, file: IrFile): Vectors {
  const machines = [...asArray<Obj>(file.data["stateMachines"]), ...(file.data["stateMachine"] ? [file.data["stateMachine"] as Obj] : [])];
  const scenarios =
    file.kind === "feature"
      ? runScenarios(ws, file).map((result) => {
          if (!result.ok) throw new Error(`the scenario ${result.id} fails: ${result.failure!.message}`);
          return { id: result.id, records: result.records };
        })
      : [];
  return {
    oracle: ORACLE_VERSION,
    ir: file.id,
    version: file.version,
    irHash: irHash(file.data),
    scenarios,
    machines: machines.flatMap(machineVectors),
    ...(file.kind === "domain" ? invariantVectors(ws, file) : {}),
    ...(file.kind === "port" ? { cases: contractCases(ws, file) } : {}),
  };
}

/** What a patch version must leave untouched: every vector, whatever the version and hash say. */
export function vectorOutputs(vectors: Vectors): Obj {
  return { scenarios: vectors.scenarios, machines: vectors.machines, invariants: vectors.invariants ?? [], cases: vectors.cases ?? [] };
}
