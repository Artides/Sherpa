import { createHash } from "node:crypto";
import { Cel } from "../cel/cel.js";
import { irHash } from "../ir/link.js";
import { isIgnored, isTerminal, statesOf } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { mutantsOf } from "./mutate.js";
import { Interpreter, type Draw, type ScenarioResult, type StepRecord } from "./run.js";
import { valuesOf } from "./samples.js";

/**
 * The version of the oracle: of the interpreter's records and, for the walks, of the generator and its seed algorithm.
 * It changes only when a computation gives another result, and then every stored oracle is rewritten by an explicit command.
 */
export const ORACLE_VERSION = "1.0.0";

/** How many walks a feature gets, and how long each may be. */
export const WALKS = 30;
export const MAX_EVENTS = 12;
/** How many seeds are tried before the generator gives up on reaching WALKS distinct walks. */
const MAX_SEEDS = 300;
/** How many events are tried at one step before the walk ends there. */
const TRIES_PER_STEP = 6;

/** A synthetic scenario: a start, events, port answers drawn from the contract, and what the interpreter recorded. */
export interface Walk {
  id: string;
  title: string;
  /** The index its seed was derived from. */
  index: number;
  start: Obj;
  steps: Obj[];
  ports: Obj[];
  records: StepRecord[];
}

export interface WalksFile {
  oracle: string;
  ir: string;
  version: string;
  irHash: string;
  /** Every walk's seed is derived from this and its index. */
  seed: string;
  /** Seeds tried, and walks dropped because the interpreter refused them or they repeated another. */
  tried: number;
  dropped: number;
  walks: Walk[];
}

/** A small seeded generator (mulberry32): the same seed gives the same numbers on every machine. */
function rngOf(seed: string): () => number {
  let a = createHash("sha256").update(seed).digest().readUInt32BE(0);
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const pick = <T>(rng: () => number, list: readonly T[]): T => list[Math.floor(rng() * list.length)]!;

/** Values of a type: the plain ones, and those of the same type already on the screen, so events act on what is shown. */
function choices(cel: Cel, type: string, resolve: Parameters<typeof valuesOf>[1], seen: readonly unknown[], rng: () => number): unknown[] {
  const plain = valuesOf(type, resolve);
  const list = type.startsWith("list<") ? valuesOf(type.slice(5, -1), resolve) : [];
  // A list of up to three items: the plain items and the items already seen.
  const lists = list.length > 0 ? [0, 1, 2, 3].map((n) => Array.from({ length: n }, () => pick(rng, [...list, ...seen.filter((v) => !cel.conforms(v, type.slice(5, -1)))]))) : [];
  const shown = seen.filter((v) => !cel.conforms(v, type));
  return [...shown, ...lists, ...plain];
}

/** Every value inside a value: what a later event or answer may reuse. */
function valuesIn(value: unknown, out: unknown[] = []): unknown[] {
  if (value === null || value === undefined) return out;
  out.push(value);
  if (Array.isArray(value)) for (const v of value) valuesIn(v, out);
  else if (typeof value === "object") for (const v of Object.values(value as Obj)) valuesIn(v, out);
  return out;
}

/** The events a person can send: those no effect or route sends on its own. */
function userEvents(feature: Obj, screen: Obj): Obj[] {
  const internal = new Set<string>();
  const visit = (v: unknown): void => {
    if (Array.isArray(v)) v.forEach(visit);
    else if (v && typeof v === "object") {
      const o = v as Obj;
      for (const key of ["onSuccess", "onFailure"]) if (typeof o[key] === "string") internal.add(o[key]);
      if (o["onArrive"] && typeof o["onArrive"]["event"] === "string") internal.add(o["onArrive"]["event"]);
      Object.values(o).forEach(visit);
    }
  };
  visit(feature);
  return asArray<Obj>(screen["viewState"]?.["events"]).filter((e) => !internal.has(e["id"]));
}

const literal = (value: unknown): string => JSON.stringify(value);

class Generator {
  private readonly cel: Cel;
  private readonly resolve;

  constructor(
    private readonly ws: Workspace,
    private readonly file: IrFile,
  ) {
    this.resolve = ws.resolver(file);
    this.cel = new Cel(this.resolve);
  }

  private run(walk: Pick<Walk, "start" | "steps" | "ports"> & { id: string }, draw?: Draw): ScenarioResult {
    return new Interpreter(this.ws, this.file, draw).run(walk);
  }

  private screen(id: string): Obj {
    return asArray<Obj>(this.file.data["screens"]).find((s) => s["id"] === id)!;
  }

  private starts(rng: () => number): Obj {
    const entries = asArray<Obj>(this.file.data["navigation"]?.["entries"]);
    const screens = asArray<Obj>(this.file.data["screens"]);
    if (entries.length > 0 && (rng() < 0.6 || screens.length === 0)) return { entry: pick(rng, entries)["id"] };
    const screen = pick(rng, screens);
    const params = asArray<Obj>(screen["params"]);
    const values = Object.fromEntries(params.map((p) => [p["id"], literal(pick(rng, choices(this.cel, p["type"], this.resolve, [], rng)))]));
    return { screen: screen["id"], ...(params.length > 0 ? { with: values } : {}) };
  }

  /** Answers drawn from the contract: a declared error now and then, else a value its postconditions accept. */
  private drawer(rng: () => number, seen: unknown[], drawn: Obj[]): Draw {
    return (call) => {
      const errors = asArray<string>(call.operation["errors"]);
      if (errors.length > 0 && rng() < 0.25) {
        const answer = { operation: call.ref, fails: pick(rng, errors) };
        drawn.push(answer);
        return answer;
      }
      const resolve = this.ws.resolver(call.port);
      const portCel = new Cel(resolve);
      const output = call.operation["output"] as string;
      // A list is built from the items a one-item answer may hold, so that a postcondition on every item leaves lists to draw.
      const items = output.startsWith("list<") ? choices(portCel, output.slice(5, -1), resolve, seen, rng).filter((v) => call.valid([v])) : [];
      const lists = items.length > 0 ? Array.from({ length: 8 }, (_, i) => Array.from({ length: 1 + (i % 3) }, () => pick(rng, items))) : [];
      const options = [...lists, ...choices(portCel, output, resolve, seen, rng)];
      const order = options.map((v) => [rng(), v] as const).sort((a, b) => a[0] - b[0]);
      const found = order.find(([, v]) => call.valid(v));
      if (!found) return undefined;
      const answer = { operation: call.ref, returns: literal(found[1]) };
      drawn.push(answer);
      return answer;
    };
  }

  /** One walk from one seed, or nothing when the interpreter refuses its start. */
  walk(index: number, seed: string): Omit<Walk, "id" | "title"> | undefined {
    const rng = rngOf(`${seed}:${index}`);
    const length = 1 + Math.floor(rng() * MAX_EVENTS);
    const walk = { id: `seed${index}`, start: this.starts(rng), steps: [] as Obj[], ports: [] as Obj[] };
    let drawn: Obj[] = [];
    let result = this.run(walk, this.drawer(rng, [], (drawn = [])));
    if (!result.ok) return undefined;
    walk.ports.push(...drawn);
    for (let n = 0; n < length; n++) {
      const last = result.records[result.records.length - 1]!;
      const screen = this.screen(last.screen);
      const machine = screen["viewState"] as Obj;
      if (isTerminal(machine, last.state)) break;
      const events = userEvents(this.file.data, screen);
      const handled = events.filter((e) => asArray<Obj>(machine["transitions"]).some((t) => t["event"] === e["id"] && statesOf(t).includes(last.state)));
      const ignored = events.filter((e) => isIgnored(machine, last.state, e["id"]));
      const seen = valuesIn([last.viewState, last.derived, ...last.calls.map((c) => c.returns)]);
      let extended = false;
      for (let tries = 0; tries < TRIES_PER_STEP && !extended; tries++) {
        const pool = handled.length > 0 && (rng() < 0.85 || ignored.length === 0) ? handled : ignored;
        if (pool.length === 0) break;
        const event = pick(rng, pool);
        const params = asArray<Obj>(event["params"]);
        const args = Object.fromEntries(params.map((p) => [p["id"], literal(pick(rng, choices(this.cel, p["type"], this.resolve, seen, rng)))]));
        const step = { send: event["id"], ...(params.length > 0 ? { with: args } : {}) };
        const next = this.run({ ...walk, steps: [...walk.steps, step] }, this.drawer(rng, seen, (drawn = [])));
        if (!next.ok) continue;
        walk.steps.push(step);
        walk.ports.push(...drawn);
        result = next;
        extended = true;
      }
      if (!extended) break;
    }
    // The script is complete: run again with no drawing, as the tests will.
    const final = this.run(walk);
    if (!final.ok) return undefined;
    return { index, start: walk.start, steps: walk.steps, ports: walk.ports, records: final.records };
  }
}

/**
 * The seed of a file's walks: the hash of what the IR says, without its version, its format version and its freeze record. A new version
 * that changes no element keeps its walks, and the tests and the code hash with them (D3); any change to an element
 * gives other walks.
 */
export function walkSeed(data: Obj): string {
  // The format version is how the file is written, not what it says: every file is seeded as written at 0.1, so a file
  // moved to 0.2 keeps its walks and the seeds of 0.1 files do not move (0104).
  const { version: _v, ...content } = data;
  return irHash({ ...content, sherpa: "0.1" });
}

/** The random walks of a feature IR: WALKS distinct walks from seeds derived from the IR hash. Throws for another kind. */
export function buildWalks(ws: Workspace, file: IrFile): WalksFile {
  if (file.kind !== "feature") throw new Error(`${file.id} is a ${file.kind}: only a feature has walks`);
  const seed = walkSeed(file.data);
  const generator = new Generator(ws, file);
  const walks: Walk[] = [];
  const seen = new Set<string>();
  let tried = 0;
  let dropped = 0;
  for (let index = 0; index < MAX_SEEDS && walks.length < WALKS; index++) {
    tried += 1;
    const walk = generator.walk(index, seed);
    const key = walk ? JSON.stringify(walk.records) : "";
    if (!walk || seen.has(key)) {
      dropped += 1;
      continue;
    }
    seen.add(key);
    const n = walks.length + 1;
    walks.push({ id: `walk${String(n).padStart(2, "0")}`, title: `Random walk ${n}`, ...walk });
  }
  return { oracle: ORACLE_VERSION, ir: file.id, version: file.version, irHash: irHash(file.data), seed, tried, dropped, walks };
}

/** The walks of a file as the vectors carry them: the records under the walk's ID, beside the written scenarios. */
export function walkVectors(walks: WalksFile): { id: string; records: StepRecord[] }[] {
  return walks.walks.map((w) => ({ id: w.id, records: w.records }));
}

export interface WalkSelfTest {
  /** Mutants that are not invalid: the changed IR still runs its written scenarios. */
  counted: number;
  /** Killed by the walks: a walk fails on the changed IR, or records something else. */
  byWalks: number;
  /** Killed by the written scenarios. */
  byScenarios: number;
  /** Killed by the scenarios and by no walk. */
  onlyScenarios: string[];
  /** byWalks / counted; 1 when nothing could be changed. */
  score: number;
}

/** The walks against the mutants of their IR: how many of the changes the scenarios are measured on a walk notices. */
export function walkSelfTest(ws: Workspace, file: IrFile, walks: WalksFile): WalkSelfTest {
  const observe = (results: readonly ScenarioResult[]): string => JSON.stringify(results.map((r) => [r.id, r.ok, r.records]));
  const runAll = (data: Obj, list: readonly Obj[]): ScenarioResult[] => list.map((s) => new Interpreter(ws, { ...file, data }).run(s));
  const scenarios = asArray<Obj>(file.data["scenarios"]);
  const walkList = walks.walks.map((w) => ({ id: w.id, start: w.start, steps: w.steps, ports: w.ports }));
  const baseScenarios = observe(runAll(file.data, scenarios));
  const baseWalks = observe(runAll(file.data, walkList));
  const report: WalkSelfTest = { counted: 0, byWalks: 0, byScenarios: 0, onlyScenarios: [], score: 1 };
  for (const mutant of mutantsOf(file).filter((m) => m.observable !== false)) {
    const data = structuredClone(file.data);
    mutant.apply(data);
    let s: ScenarioResult[];
    let w: ScenarioResult[];
    try {
      s = runAll(data, scenarios);
      w = runAll(data, walkList);
    } catch {
      continue;
    }
    report.counted += 1;
    const killedByScenarios = s.some((r) => !r.ok) || observe(s) !== baseScenarios;
    const killedByWalks = w.some((r) => !r.ok) || observe(w) !== baseWalks;
    if (killedByScenarios) report.byScenarios += 1;
    if (killedByWalks) report.byWalks += 1;
    if (killedByScenarios && !killedByWalks) report.onlyScenarios.push(mutant.change);
  }
  report.score = report.counted === 0 ? 1 : report.byWalks / report.counted;
  return report;
}
