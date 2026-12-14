/** A parsed type reference of the IR. */
export type TypeExpr =
  | { kind: "prim"; name: Primitive }
  | { kind: "unit" }
  | { kind: "list"; item: TypeExpr }
  | { kind: "map"; key: TypeExpr; value: TypeExpr }
  | { kind: "named"; alias?: string; name: string };

export const PRIMITIVES = ["string", "int", "double", "bool", "bytes", "timestamp", "duration"] as const;
export type Primitive = (typeof PRIMITIVES)[number];

/** Parses `string`, `Note`, `domain.Note`, `list<T>`, `map<K, V>`, `unit`. */
export function parseType(ref: string): TypeExpr | undefined {
  const text = ref.trim();
  if (text === "unit") return { kind: "unit" };
  if ((PRIMITIVES as readonly string[]).includes(text)) return { kind: "prim", name: text as Primitive };
  const list = /^list<(.+)>$/.exec(text);
  if (list) {
    const item = parseType(list[1]!);
    return item ? { kind: "list", item } : undefined;
  }
  const map = /^map<(.+)>$/.exec(text);
  if (map) {
    const inner = map[1]!;
    let depth = 0;
    for (let i = 0; i < inner.length; i++) {
      const c = inner[i];
      if (c === "<") depth++;
      else if (c === ">") depth--;
      else if (c === "," && depth === 0) {
        const key = parseType(inner.slice(0, i));
        const value = parseType(inner.slice(i + 1));
        return key && value ? { kind: "map", key, value } : undefined;
      }
    }
    return undefined;
  }
  const named = /^(?:([a-z][A-Za-z0-9]*)\.)?([A-Za-z][A-Za-z0-9]*)$/.exec(text);
  if (!named) return undefined;
  return named[1] ? { kind: "named", alias: named[1], name: named[2]! } : { kind: "named", name: named[2]! };
}

export function showType(type: TypeExpr): string {
  switch (type.kind) {
    case "prim":
      return type.name;
    case "unit":
      return "unit";
    case "list":
      return `list<${showType(type.item)}>`;
    case "map":
      return `map<${showType(type.key)}, ${showType(type.value)}>`;
    case "named":
      return type.alias ? `${type.alias}.${type.name}` : type.name;
  }
}

/** A named type as the IR declares it, with the file it lives in. */
export interface TypeDef {
  id: string;
  kind: "entity" | "value" | "enum";
  fields?: { id: string; type: string }[];
  values?: { id: string }[];
  invariants?: { id: string; expr: string }[];
  /** Resolves the type references of this definition's fields. */
  resolve: TypeResolver;
}

/** Finds the definition of a named type, as seen from one IR file. */
export type TypeResolver = (type: { alias?: string; name: string }) => TypeDef | undefined;
