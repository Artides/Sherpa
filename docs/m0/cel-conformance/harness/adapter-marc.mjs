// @marcbachmann/cel-js
import { Environment, ParseError, Optional } from "@marcbachmann/cel-js";
import { UnsignedInt, Duration } from "@marcbachmann/cel-js/evaluator";
import { anyPack, anyUnpack, NullValue, TimestampSchema, DurationSchema } from "@bufbuild/protobuf/wkt";
import { create } from "@bufbuild/protobuf";
import { registry } from "./common.mjs";

export const name = "@marcbachmann/cel-js";

function toValue(v) {
  switch (typeof v) {
    case "number": return { kind: { case: "doubleValue", value: v } };
    case "boolean": return { kind: { case: "boolValue", value: v } };
    case "bigint": return { kind: { case: "int64Value", value: v } };
    case "string": return { kind: { case: "stringValue", value: v } };
  }
  if (v === null) return { kind: { case: "nullValue", value: NullValue.NULL_VALUE } };
  if (v instanceof Uint8Array) return { kind: { case: "bytesValue", value: v } };
  if (v instanceof UnsignedInt) return { kind: { case: "uint64Value", value: v.value } };
  if (v instanceof Date) {
    const ms = v.getTime(); const s = Math.floor(ms / 1000);
    return { kind: { case: "objectValue", value: anyPack(TimestampSchema, create(TimestampSchema, { seconds: BigInt(s), nanos: (ms - s * 1000) * 1e6 })) } };
  }
  if (v instanceof Duration) return { kind: { case: "objectValue", value: anyPack(DurationSchema, create(DurationSchema, { seconds: v.seconds, nanos: v.nanos })) } };
  if (Array.isArray(v) || v instanceof Set) return { kind: { case: "listValue", value: { values: Array.from(v).map(toValue) } } };
  if (v instanceof Map) return { kind: { case: "mapValue", value: { entries: Array.from(v.entries()).map(([k, x]) => ({ key: toValue(k), value: toValue(x) })) } } };
  if (v instanceof Optional) throw new Error("optional result has no cel.expr.Value form");
  if (v?.constructor?.name === "Type") return { kind: { case: "typeValue", value: v.name } };
  if (typeof v === "object" && (v.constructor === Object || v.constructor === undefined))
    return { kind: { case: "mapValue", value: { entries: Object.entries(v).map(([k, x]) => ({ key: toValue(k), value: toValue(x) })) } } };
  throw new Error(`unrecognised result: ${v?.constructor?.name ?? typeof v}`);
}
function fromValue(v) {
  switch (v.kind.case) {
    case "nullValue": return null;
    case "uint64Value": return new UnsignedInt(v.kind.value);
    case "listValue": return v.kind.value.values.map(fromValue);
    case "mapValue": { const m = new Map(); for (const e of v.kind.value.entries) m.set(fromValue(e.key), fromValue(e.value)); return m; }
    case "objectValue": {
      const u = anyUnpack(v.kind.value, registry);
      if (u?.$typeName === "google.protobuf.Timestamp") return new Date(Number(u.seconds) * 1000 + u.nanos / 1e6);
      if (u?.$typeName === "google.protobuf.Duration") return new Duration(u.seconds, u.nanos);
      throw new Error("protobuf message binding: " + v.kind.value.typeUrl);
    }
    case "typeValue": throw new Error("type value binding");
    case "enumValue": return BigInt(v.kind.value.value);
    default: return v.kind.value;
  }
}
const PRIM = { 1: "bool", 2: "int", 3: "uint", 4: "double", 5: "string", 6: "bytes" };
function typeStr(t) {
  const k = t.typeKind;
  switch (k.case) {
    case "dyn": return "dyn";
    case "null": return "null";
    case "primitive": return PRIM[k.value];
    case "wellKnown": if (k.value === 2) return "timestamp"; if (k.value === 3) return "duration"; return "dyn";
    case "listType": return `list<${typeStr(k.value.elemType)}>`;
    case "mapType": return `map<${typeStr(k.value.keyType)}, ${typeStr(k.value.valueType)}>`;
    case "type": return "type";
    case "typeParam": return "dyn";
    case "abstractType": return `${k.value.name === "optional_type" ? "optional" : k.value.name}<${k.value.parameterTypes.map(typeStr).join(", ")}>`;
    default: throw new Error("type not expressible: " + k.case + (k.case === "messageType" ? " " + k.value : ""));
  }
}

export function run(t, mode) {
  const o = t.original;
  const typed = o.resultMatcher.case === "typedResult";
  let env;
  try {
    // heterogeneous literals are legal CEL; the library rejects them unless this is switched off
    env = new Environment({ unlistedVariablesAreDyn: true, homogeneousAggregateLiterals: false, enableOptionalTypes: true });
    for (const d of o.typeEnv) {
      if (d.declKind.case === "function") {
        for (const ov of d.declKind.value.overloads) {
          const ps = ov.params.map(typeStr);
          if (ov.isInstanceFunction) env.registerFunction({ name: d.name, receiverType: ps[0], returnType: typeStr(ov.resultType), handler: () => null, params: ps.slice(1).map((type, i) => ({ name: "p" + i, type })) });
          else env.registerFunction(`${d.name}(${ps.join(", ")}): ${typeStr(ov.resultType)}`, () => null);
        }
      } else env.registerVariable(d.name, typeStr(d.declKind.value.type));
    }
  } catch (e) { return { phase: "check", error: "environment: " + e.message.split("\n")[0] }; }
  let fn;
  try { fn = env.parse(o.expr); } catch (e) { return { phase: e instanceof ParseError ? "parse" : "check", error: (e.summary ?? e.message) }; }
  if (typed || (mode === "check" && !o.disableCheck)) {
    const c = fn.check();
    if (!c.valid) return { phase: c.error instanceof ParseError ? "parse" : "check", error: c.error.summary ?? c.error.message };
    if (typed) return { type: c.type === "list" ? "list(dyn)" : c.type === "map" ? "map(dyn, dyn)" : c.type };
  }
  let result;
  try {
    const bindings = {};
    for (const [k, v] of Object.entries(o.bindings)) bindings[k] = fromValue(v.kind.value);
    result = fn(bindings);
    if (result instanceof Promise) return { unsupported: "asynchronous result" };
  } catch (e) { return { phase: "eval", error: e.summary ?? e.message }; }
  try { return { value: toValue(result) }; } catch (e) { return { unsupported: e.message }; }
}
