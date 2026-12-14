/**
 * Reads a design token file in the DTCG 2025.10 format and lists its tokens by type.
 * A token is an object with `$value`; its type is its own `$type` or the one of the closest group that has one.
 */
export function tokensByType(tree: unknown): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  const visit = (node: unknown, path: string[], inherited: string | undefined): void => {
    if (node === null || typeof node !== "object" || Array.isArray(node)) return;
    const record = node as Record<string, unknown>;
    const type = typeof record["$type"] === "string" ? (record["$type"] as string) : inherited;
    if ("$value" in record) {
      if (type) (out[type] ??= []).push(path.join("."));
      return;
    }
    for (const [name, child] of Object.entries(record)) {
      if (!name.startsWith("$")) visit(child, [...path, name], type);
    }
  };
  visit(tree, [], undefined);
  return out;
}

/** The value a profile constraint reads as `tokens`: `tokens.transitions`, `tokens.durations` and so on. */
export function tokenIndex(tree: unknown): Record<string, string[]> {
  const byType = tokensByType(tree);
  const index: Record<string, string[]> = { durations: [], cubicBeziers: [], transitions: [] };
  for (const [type, paths] of Object.entries(byType)) index[`${type}s`] = paths;
  return index;
}
