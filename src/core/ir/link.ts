import type { Diagnostic } from "../diagnostics.js";
import { asArray, hashOf, satisfies, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

const PROSE = new Set(["title", "description", "rationale", "origin", "annotations"]);

/** An element without its prose: what a dependent relies on. */
export function stripProse(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(stripProse);
  if (value !== null && typeof value === "object") {
    const out: Obj = {};
    for (const [key, item] of Object.entries(value)) if (!PROSE.has(key)) out[key] = stripProse(item);
    return out;
  }
  return value;
}

const COLLECTION: Record<string, (data: Obj) => Obj[]> = {
  type: (d) => asArray(d["types"]),
  error: (d) => asArray(d["errors"]),
  event: (d) => asArray(d["events"]),
  stateMachine: (d) => [...asArray<Obj>(d["stateMachines"]), ...(d["stateMachine"] ? [d["stateMachine"] as Obj] : [])],
  operation: (d) => asArray(d["operations"]),
  useCase: (d) => asArray(d["useCases"]),
  screen: (d) => asArray(d["screens"]),
  entry: (d) => asArray(d["navigation"]?.["entries"]),
  exit: (d) => asArray(d["navigation"]?.["exits"]),
};

/** The element a file provides under a kind and an ID. */
export function providedElement(file: IrFile, kind: string, id: string): Obj | undefined {
  return COLLECTION[kind]?.(file.data).find((e) => e["id"] === id);
}

/** What a file provides: `provides` entries whose element exists. */
export function providedKind(file: IrFile, id: string): string | undefined {
  return asArray<Obj>(file.data["provides"]).find((p) => p["element"] === id)?.["kind"];
}

/** The interface snapshot a requirement must carry, computed from the provider. */
export function snapshotOf(provider: IrFile, uses: readonly string[]): Obj {
  const elements = uses.map((id) => {
    const kind = providedKind(provider, id) ?? "type";
    return { id, kind, signature: stripProse(providedElement(provider, kind, id) ?? {}) as Obj };
  });
  return { version: provider.version, hash: hashOf(elements), elements };
}

/** The hash of an IR file's content: everything but its freeze record. */
export function irHash(data: Obj): string {
  const { frozen: _frozen, status: _status, ...content } = data;
  // The lock a freeze puts on each scenario (0055) is the record of an approval, not what was approved.
  if (Array.isArray(content["scenarios"])) content["scenarios"] = (content["scenarios"] as Obj[]).map(({ lock: _lock, ...s }) => s);
  return hashOf(content);
}

function eachIdCollection(value: unknown, path: (string | number)[], visit: (items: Obj[], path: (string | number)[]) => void): void {
  if (Array.isArray(value)) {
    if (value.length > 0 && value.every((v) => v !== null && typeof v === "object" && !Array.isArray(v) && typeof v["id"] === "string")) {
      visit(value as Obj[], path);
    }
    value.forEach((item, i) => eachIdCollection(item, [...path, i], visit));
  } else if (value !== null && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) {
      if (key === "snapshot") continue;
      eachIdCollection(item, [...path, key], visit);
    }
  }
}

/** Unique IDs, version ranges, provided elements, interface snapshots and acyclic dependencies. */
export function linkFile(ws: Workspace, file: IrFile): Diagnostic[] {
  const out: Diagnostic[] = [];
  const add = (path: (string | number)[], rule: string, message: string) => out.push(file.source.finding(path, rule, message));

  eachIdCollection(file.data, [], (items, path) => {
    const seen = new Set<string>();
    items.forEach((item, i) => {
      if (seen.has(item["id"])) add([...path, i, "id"], "ids/unique", `the ID ${item["id"]} is used twice in ${path.join(".")}`);
      seen.add(item["id"]);
    });
  });

  asArray<Obj>(file.data["provides"]).forEach((provided, i) => {
    if (!providedElement(file, provided["kind"], provided["element"])) {
      add(["provides", i], "link/provides", `the file provides the ${provided["kind"]} ${provided["element"]}, which it does not define`);
    }
  });

  const aliases = new Set<string>();
  asArray<Obj>(file.data["requires"]).forEach((requirement, i) => {
    const at = ["requires", i];
    if (aliases.has(requirement["as"])) add([...at, "as"], "link/alias", `the alias ${requirement["as"]} is used twice`);
    aliases.add(requirement["as"]);
    const provider = ws.providerOf(file, requirement);
    if (!provider) {
      add([...at, "ir"], "link/unknown-ir", `there is no IR ${requirement["ir"]}`);
      return;
    }
    if (!satisfies(provider.version, requirement["version"])) {
      add([...at, "version"], "link/version", `${requirement["ir"]} is at version ${provider.version}, outside ${requirement["version"]}`);
    }
    const uses = asArray<string>(requirement["uses"]);
    let complete = true;
    uses.forEach((id, j) => {
      if (!providedKind(provider, id)) {
        add([...at, "uses", j], "link/not-provided", `${requirement["ir"]} does not provide ${id}`);
        complete = false;
      }
    });
    if (!complete) return;
    const expected = snapshotOf(provider, uses);
    const actual = requirement["snapshot"] as Obj | undefined;
    if (!actual) {
      add(at, "link/snapshot", `the requirement on ${requirement["ir"]} has no interface snapshot; run "sherpa ir link"`);
    } else if (hashOf(actual) !== hashOf(expected)) {
      add([...at, "snapshot"], "link/snapshot", `the interface snapshot of ${requirement["ir"]} is not what ${requirement["ir"]} ${provider.version} declares; run "sherpa ir link"`);
    }
  });

  const cycle = findCycle(ws, file);
  if (cycle) add(["requires"], "link/cycle", `the dependencies form a cycle: ${cycle.join(" -> ")}`);
  return out;
}

function findCycle(ws: Workspace, start: IrFile): string[] | undefined {
  const visit = (file: IrFile, trail: string[]): string[] | undefined => {
    for (const requirement of asArray<Obj>(file.data["requires"])) {
      const next = ws.file(requirement["ir"]);
      if (!next) continue;
      if (next.id === start.id) return [...trail, next.id];
      if (trail.includes(next.id)) continue;
      const found = visit(next, [...trail, next.id]);
      if (found) return found;
    }
    return undefined;
  };
  return visit(start, [start.id]);
}

/** The files in an order where each comes after what it requires. */
export function dependencyOrder(ws: Workspace): IrFile[] {
  const done: IrFile[] = [];
  const visit = (file: IrFile, trail: Set<string>): void => {
    if (done.includes(file) || trail.has(file.id)) return;
    trail.add(file.id);
    for (const requirement of asArray<Obj>(file.data["requires"])) {
      const next = ws.file(requirement["ir"]);
      if (next) visit(next, trail);
    }
    done.push(file);
  };
  for (const file of ws.files) visit(file, new Set());
  return done;
}
