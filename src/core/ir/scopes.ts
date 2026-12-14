import type { Scope } from "../cel/cel.js";
import { asArray, lowerFirst, type Obj } from "../util.js";

/** The types of a list of fields or parameters, by name. */
export function fieldScope(fields: unknown): Scope {
  const scope: Scope = {};
  for (const field of asArray<Obj>(fields)) scope[field["id"]] = field["type"];
  return scope;
}

/** What an expression of a screen may read: `state`, the parameters, the fields and the derived fields. */
export function screenScope(screen: Obj, withDerived = true): Scope {
  const viewState = (screen["viewState"] ?? {}) as Obj;
  return {
    state: "string",
    ...fieldScope(screen["params"]),
    ...fieldScope(viewState["fields"]),
    ...(withDerived ? fieldScope(viewState["derived"]) : {}),
  };
}

export function eventOf(machine: Obj, id: string): Obj | undefined {
  return asArray<Obj>(machine["events"]).find((e) => e["id"] === id);
}

/** The name an invariant uses for the value it constrains: the type's ID with a lower-case first letter. */
export function subjectName(typeId: string): string {
  return lowerFirst(typeId);
}

export function statesOf(transition: Obj): string[] {
  const from = transition["from"];
  return Array.isArray(from) ? (from as string[]) : [from as string];
}

export function isTerminal(machine: Obj, state: string): boolean {
  return asArray<Obj>(machine["states"]).some((s) => s["id"] === state && s["terminal"] === true);
}

export function isIgnored(machine: Obj, state: string, event: string): boolean {
  return asArray<Obj>(machine["ignored"]).some((i) => asArray(i["states"]).includes(state) && asArray(i["events"]).includes(event));
}

/** Every node of a view, depth first, with the item variables of the lists around it. */
export function* walkNodes(nodes: unknown, path: (string | number)[], items: Scope = {}, lists: Obj[] = []): Generator<{ node: Obj; path: (string | number)[]; items: Scope; lists: Obj[] }> {
  const list = asArray<Obj>(nodes);
  for (let i = 0; i < list.length; i++) {
    const node = list[i]!;
    const here = [...path, i];
    yield { node, path: here, items, lists };
    if (node["children"]) {
      const inner = node["kind"] === "list" && node["items"] ? { ...items, [node["items"]["as"]]: "dyn" } : items;
      const around = node["kind"] === "list" ? [...lists, node] : lists;
      yield* walkNodes(node["children"], [...here, "children"], inner, around);
    }
  }
}

/** Splits `alias.name` into its parts; a bare name has no alias. */
export function splitRef(ref: string): { alias?: string; name: string } {
  const dot = ref.indexOf(".");
  return dot < 0 ? { name: ref } : { alias: ref.slice(0, dot), name: ref.slice(dot + 1) };
}
