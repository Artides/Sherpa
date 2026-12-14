import { Cel, durationNear } from "../cel/cel.js";
import { parseType, type TypeDef, type TypeExpr, type TypeResolver } from "../ir/types.js";
import { fieldScope, subjectName } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

/** A value of a type and the first invariant it breaks, in the order of the IR; null when it breaks none. */
export interface InvariantVector {
  type: string;
  value: unknown;
  broken: string | null;
}

/** Calls to make on a new implementation of a port. Each call satisfies the preconditions of its operation. */
export interface ContractCase {
  id: string;
  calls: { operation: string; args: Obj }[];
}

const MAX_TRIES = 5000;

/** The whole numbers written in a list of expressions: where the behavior is likely to change. */
function boundaries(exprs: readonly string[]): number[] {
  const found = new Set<number>();
  for (const expr of exprs) for (const m of expr.replace(/"(?:[^"\\]|\\.)*"/g, "").matchAll(/\b\d+\b/g)) found.add(Number(m[0]));
  return [...found].sort((a, b) => a - b);
}

/** The instants and the durations written in a list of expressions, each with the values one millisecond to either side. */
function moments(exprs: readonly string[]): { timestamps: string[]; durations: string[] } {
  const near = <T>(list: T[], around: (x: T) => string[]): string[] => [...new Set(list.flatMap(around))];
  const stamp = (ms: number) => new Date(ms).toISOString().replace(".000Z", "Z");
  const found = (name: string) => exprs.flatMap((e) => [...e.matchAll(new RegExp(`\\b${name}\\(\\s*"([^"]+)"\\s*\\)`, "g"))].map((m) => m[1]!));
  return {
    timestamps: near(found("timestamp").map((t) => new Date(t).getTime()).filter((t) => !Number.isNaN(t)), (t) => [stamp(t), stamp(t - 1), stamp(t + 1)]),
    durations: near(found("duration"), (d) => {
      try {
        return [durationNear(d, 0), durationNear(d, -1), durationNear(d, 1)];
      } catch {
        return [];
      }
    }),
  };
}

interface Limits {
  numbers: readonly number[];
  timestamps: readonly string[];
  durations: readonly string[];
}

/** Values of a type worth trying, the plainest first. Deterministic. */
function candidates(type: TypeExpr | undefined, resolve: TypeResolver, all: Limits): unknown[] {
  const limits = all.numbers;
  if (!type) return [];
  switch (type.kind) {
    case "prim":
      // Values on which two platforms most easily disagree: a no-break space is white space, and a character outside the
      // basic plane is one character though two UTF-16 units, so a text of them at a limit is within the limit.
      if (type.name === "string") return ["Sample", "", " ", "\u00a0", "a", ...limits.filter((n) => n > 0 && n <= 100000).flatMap((n) => ["a".repeat(n), "a".repeat(n + 1), "\u{1F600}".repeat(n)])];
      if (type.name === "int") return [...new Set([1, 0, -1, ...limits.flatMap((n) => [n - 1, n, n + 1])])];
      if (type.name === "double") return [1.5, 0, -1.5];
      if (type.name === "bool") return [true, false];
      // The wire forms: an instant with and without a fraction and the first one there is; a span that is zero, negative
      // and less than a second; bytes at the sizes the expressions mention.
      if (type.name === "timestamp") return [...new Set(["2026-01-02T03:04:05Z", "1970-01-01T00:00:00Z", "2026-01-02T03:04:05.250Z", ...all.timestamps])];
      if (type.name === "duration") return [...new Set(["90s", "0s", "-1s", "0.25s", ...all.durations])];
      if (type.name === "bytes") return ["AQID", "", ...limits.filter((n) => n > 0 && n <= 100000).flatMap((n) => [Buffer.alloc(n, 97).toString("base64"), Buffer.alloc(n + 1, 97).toString("base64")])];
      return [];
    case "unit":
      return [null];
    case "list": {
      const item = candidates(type.item, resolve, all)[0];
      return item === undefined ? [[]] : [[], [item]];
    }
    case "map":
      return [{}];
    case "named": {
      const def = resolve(type);
      if (!def) return [];
      if (def.kind === "enum") return asArray<Obj>(def.values).map((v) => v["id"]);
      const base = baseOf(def);
      return base === undefined ? [] : [base];
    }
  }
}

/** Plain values of a type, as the contract cases and the random walks try them. Deterministic. */
export function valuesOf(type: string, resolve: TypeResolver): unknown[] {
  const parsed = parseType(type);
  const def = parsed?.kind === "named" ? resolve(parsed) : undefined;
  if (def && def.kind !== "enum" && def.fields) return variantsOf(def);
  return candidates(parsed, resolve, { numbers: [], timestamps: [], durations: [] });
}

/** A valid value of an entity or value type, and the valid values that differ from it in one field. */
function variantsOf(def: TypeDef): Obj[] {
  const base = baseOf(def);
  if (base === undefined) return [];
  const out: Obj[] = [base];
  for (const [field, list] of fieldChoices(def)) {
    for (const candidate of list) {
      if (candidate === base[field] || (typeof candidate === "string" && candidate.length > 200)) continue;
      const value = { ...base, [field]: candidate };
      if (broken(def, value) === null) out.push(value);
    }
  }
  return out;
}

function broken(def: TypeDef, value: unknown): string | null {
  const cel = new Cel(def.resolve);
  const name = subjectName(def.id);
  for (const invariant of asArray<Obj>(def.invariants)) {
    if (cel.evaluate(invariant["expr"], { [name]: def.id }, { [name]: value }) !== true) return invariant["id"];
  }
  return null;
}

function fieldChoices(def: TypeDef): [string, unknown[]][] {
  const exprs = asArray<Obj>(def.invariants).map((i) => i["expr"] as string);
  const limits = { numbers: boundaries(exprs), ...moments(exprs) };
  return asArray<Obj>(def.fields).map((f) => [f["id"] as string, candidates(parseType(f["type"]), def.resolve, limits)]);
}

/** Every combination, the first choices first, up to a bound. */
function* combinations(choices: readonly [string, unknown[]][]): Generator<Obj> {
  const index = choices.map(() => 0);
  if (choices.some(([, list]) => list.length === 0)) return;
  for (let n = 0; n < MAX_TRIES; n++) {
    yield Object.fromEntries(choices.map(([id, list], i) => [id, list[index[i]!]]));
    let at = choices.length - 1;
    while (at >= 0 && ++index[at]! >= choices[at]![1].length) index[at--] = 0;
    if (at < 0) return;
  }
}

/** A value of an entity or value type that breaks no invariant. */
export function baseOf(def: TypeDef): Obj | undefined {
  for (const value of combinations(fieldChoices(def))) if (broken(def, value) === null) return value;
  return undefined;
}

/** A valid value of every entity and value type of a domain IR, and values that differ from it in one field. */
export function invariantVectors(ws: Workspace, file: IrFile): { samples: Obj; invariants: InvariantVector[] } {
  const resolve = ws.resolver(file);
  const samples: Obj = {};
  const invariants: InvariantVector[] = [];
  for (const type of asArray<Obj>(file.data["types"])) {
    if (type["kind"] === "enum") continue;
    const def = resolve({ name: type["id"] })!;
    const base = baseOf(def);
    if (base === undefined) throw new Error(`no value of ${type["id"]} that satisfies its invariants was found in ${MAX_TRIES} tries`);
    samples[type["id"]] = base;
    if (asArray(def.invariants).length === 0) continue;
    invariants.push({ type: def.id, value: base, broken: null });
    for (const [field, list] of fieldChoices(def)) {
      for (const candidate of list) {
        if (candidate === base[field]) continue;
        const value = { ...base, [field]: candidate };
        invariants.push({ type: def.id, value, broken: broken(def, value) });
      }
    }
  }
  return { samples, invariants };
}

/** The calls the contract of a port is checked with: per operation, arguments on both sides of what its conditions mention. */
export function contractCases(ws: Workspace, file: IrFile): ContractCase[] {
  const resolve = ws.resolver(file);
  const cel = new Cel(resolve);
  const cases: ContractCase[] = [];
  const first: { operation: string; args: Obj }[] = [];
  for (const operation of asArray<Obj>(file.data["operations"])) {
    const inputs = asArray<Obj>(operation["input"]);
    const scope = fieldScope(inputs);
    const conditions = [...asArray<Obj>(operation["preconditions"]), ...asArray<Obj>(operation["postconditions"])].map((c) => c["expr"] as string);
    const limits = { numbers: boundaries(conditions), ...moments(conditions) };
    // An argument of an entity type is tried in every valid combination of short values of its fields.
    const choices: [string, unknown[]][] = inputs.map((input) => {
      const type = parseType(input["type"]);
      const def = type?.kind === "named" ? resolve(type) : undefined;
      if (!def || def.kind === "enum") return [input["id"], candidates(type, resolve, limits)];
      const short = fieldChoices(def).map(([id, list]): [string, unknown[]] => [id, list.filter((v) => typeof v !== "string" || v.length < 200)]);
      return [input["id"], [...combinations(short)].filter((value) => broken(def, value) === null).slice(0, 500)];
    });
    // Keep the calls that bring a value not tried yet, so that few calls cover every value.
    const tried = new Set<string>();
    let kept = 0;
    for (const args of inputs.length === 0 ? [{}] : combinations(choices)) {
      const allowed = asArray<Obj>(operation["preconditions"]).every((pre) => cel.evaluate(pre["expr"], scope, args) === true);
      if (!allowed) continue;
      const parts = Object.entries(args).flatMap(([name, value]) => (value !== null && typeof value === "object" ? Object.entries(value).map(([k, v]) => `${name}.${k}=${JSON.stringify(v)}`) : [`${name}=${JSON.stringify(value)}`]));
      if (kept > 0 && parts.every((part) => tried.has(part))) continue;
      for (const part of parts) tried.add(part);
      if (kept === 0) first.push({ operation: operation["id"], args });
      cases.push({ id: `${operation["id"]}-${++kept}`, calls: [{ operation: operation["id"], args }] });
    }
    if (kept === 0) throw new Error(`no arguments that satisfy the preconditions of ${operation["id"]} were found`);
  }
  if (first.length > 1) cases.push({ id: "in-order", calls: first });
  return cases;
}

/** What a call of a port made a real implementation do, checked against the IR. Gives what is wrong, or nothing. */
export function checkObservation(ws: Workspace, file: IrFile, seen: Obj): string | undefined {
  const operation = asArray<Obj>(file.data["operations"]).find((o) => o["id"] === seen["operation"]);
  if (!operation) return `the port has no operation ${seen["operation"]}`;
  const cel = new Cel(ws.resolver(file));
  if (seen["error"] !== undefined) {
    return asArray(operation["errors"]).includes(seen["error"]) ? undefined : `${operation["id"]} failed with ${seen["error"]}, which the operation does not declare`;
  }
  const problem = operation["output"] === "unit" ? undefined : cel.conforms(seen["result"], operation["output"]);
  if (problem) return `the result of ${operation["id"]} is not a ${operation["output"]}: ${problem}`;
  const scope = { ...fieldScope(operation["input"]), result: operation["output"] };
  for (const post of asArray<Obj>(operation["postconditions"])) {
    if (cel.evaluate(post["expr"], scope, { ...(seen["args"] as Obj), result: seen["result"] }) !== true) return `the result of ${operation["id"]} breaks the postcondition ${post["id"]} (${post["expr"]})`;
  }
  return undefined;
}
