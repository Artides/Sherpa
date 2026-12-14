import type { CallRequest, CallResult, ModelRunner, Sampling } from "../model/runner.js";
import type { Flag } from "./findings.js";

/** A flag a judge raised, with the call that raised it: what a caller acts on beside the flag (a fact it downgrades). */
export interface Raised<T> {
  flag: Flag;
  result: CallResult<T>;
}

/**
 * One judge call, sampled as its role says (S0-05, J-10): with one sample it is the call as before, label and all; with N,
 * N calls labelled `#s1`…`#sN`, each cached and replayable on its own, and their flags aggregated by ID.
 */
export async function judged<T>(runner: ModelRunner, request: CallRequest, toFlags: (result: CallResult<T>) => Flag[]): Promise<Raised<T>[]> {
  const sampling = runner.sampling(request.role);
  if (sampling.samples <= 1) {
    const result = await runner.call<T>(request);
    return toFlags(result).map((flag) => ({ flag, result }));
  }
  const per: Raised<T>[][] = [];
  for (let i = 1; i <= sampling.samples; i++) {
    const result = await runner.call<T>({ ...request, label: `${request.label}#s${i}` });
    per.push(toFlags(result).map((flag) => ({ flag, result })));
  }
  return aggregate(per, sampling);
}

/**
 * The flags of N samples as one review: a flag ID is kept when it was raised in enough samples (any: one; majority: more
 * than half; k-of-n: k), as the first sample that raised it raised it. In the order the IDs first appear.
 */
export function aggregate<X extends { flag: Flag }>(per: readonly (readonly X[])[], sampling: Sampling): X[] {
  const need = sampling.aggregate === "any" ? 1 : sampling.aggregate === "majority" ? Math.floor(per.length / 2) + 1 : sampling.k ?? per.length;
  const first = new Map<string, X>();
  const raised = new Map<string, number>();
  for (const sample of per) {
    for (const id of new Set(sample.map((x) => x.flag.id))) raised.set(id, (raised.get(id) ?? 0) + 1);
    for (const x of sample) if (!first.has(x.flag.id)) first.set(x.flag.id, x);
  }
  return [...first.values()].filter((x) => raised.get(x.flag.id)! >= need);
}
