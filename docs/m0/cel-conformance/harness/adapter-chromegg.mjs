// cel-js (ChromeGG). The library has no int/uint/double distinction (all JS numbers) and no
// checker, so results are compared LOOSELY: numbers by numeric value whatever the CEL type.
// Its figures are therefore an upper bound and are not comparable one-to-one with the strict ones.
import { evaluate, parse } from "cel-js";
import { anyUnpack } from "@bufbuild/protobuf/wkt";
import { registry } from "./common.mjs";

export const name = "cel-js (ChromeGG)";

function loose(v) {
  switch (v.kind.case) {
    case "nullValue": return null;
    case "int64Value": case "uint64Value": return Number(v.kind.value);
    case "listValue": return v.kind.value.values.map(loose);
    case "mapValue": return Object.fromEntries(v.kind.value.entries.map((e) => [String(loose(e.key)), loose(e.value)]));
    case "bytesValue": return Array.from(v.kind.value);
    case "objectValue": {
      const u = anyUnpack(v.kind.value, registry);
      if (u?.$typeName === "google.protobuf.Timestamp") return new Date(Number(u.seconds) * 1000 + u.nanos / 1e6);
      throw new Error("protobuf message: " + v.kind.value.typeUrl);
    }
    case "typeValue": throw new Error("type value");
    case "enumValue": return v.kind.value.value;
    default: return v.kind.value;
  }
}
function same(a, e) {
  if (typeof e === "number") return (typeof a === "number" || typeof a === "bigint") && (Number(a) === e || (Number.isNaN(Number(a)) && Number.isNaN(e)));
  if (e === null || typeof e !== "object") return a === e;
  if (e instanceof Date) return a instanceof Date && a.getTime() === e.getTime();
  if (Array.isArray(e)) {
    const arr = a instanceof Uint8Array ? Array.from(a) : a;
    return Array.isArray(arr) && arr.length === e.length && e.every((x, i) => same(arr[i], x));
  }
  if (a === null || typeof a !== "object") return false;
  const ao = a instanceof Map ? Object.fromEntries([...a].map(([k, x]) => [String(k), x])) : a;
  const ek = Object.keys(e);
  return Object.keys(ao).length === ek.length && ek.every((k) => same(ao[k], e[k]));
}

export function run(t, mode) {
  const o = t.original;
  if (o.resultMatcher.case === "typedResult" || mode === "check") return { unsupported: "the library has no type checker" };
  let p;
  try { p = parse(o.expr); } catch (e) { return { phase: "parse", error: e.message }; }
  if (!p.isSuccess) return { phase: "parse", error: p.errors.join("; ").slice(0, 200) };
  let result;
  try {
    const bindings = {};
    for (const [k, v] of Object.entries(o.bindings)) bindings[k] = loose(v.kind.value);
    result = evaluate(p.cst, bindings);
  } catch (e) { return { phase: "eval", error: e.message }; }
  return { loose: (expected) => same(result, loose(expected)) };
}
