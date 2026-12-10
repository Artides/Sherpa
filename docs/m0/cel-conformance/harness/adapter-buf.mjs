// @bufbuild/cel. `check` is not part of the package's public exports in 0.6.2;
// it is reached here by file path (dist/esm/check.js), as the library's own tests do from source.
import { parse, plan, celEnv, isCelError, celUint, isCelUint, celList, isCelList, celMap, isCelMap,
  isCelType, CelScalar, listType, mapType, objectType, celFunc, celMethod } from "@bufbuild/cel";
import { strings } from "@bufbuild/cel/ext";
import { check, outputType } from "../node_modules/@bufbuild/cel/dist/esm/check.js";
import { protoTypeToCelType } from "../node_modules/@bufbuild/cel/dist/esm/checker.js";
import { anyPack, anyUnpack, NullValue } from "@bufbuild/protobuf/wkt";
import { isReflectMessage } from "@bufbuild/protobuf/reflect";
import { registry } from "./common.mjs";

export const name = "@bufbuild/cel";

function toValue(v) {
  switch (typeof v) {
    case "number": return { kind: { case: "doubleValue", value: v } };
    case "boolean": return { kind: { case: "boolValue", value: v } };
    case "bigint": return { kind: { case: "int64Value", value: v } };
    case "string": return { kind: { case: "stringValue", value: v } };
  }
  if (v === null) return { kind: { case: "nullValue", value: NullValue.NULL_VALUE } };
  if (v instanceof Uint8Array) return { kind: { case: "bytesValue", value: v } };
  if (isCelUint(v)) return { kind: { case: "uint64Value", value: v.value } };
  if (isCelType(v)) return { kind: { case: "typeValue", value: v.name } };
  if (isCelList(v)) return { kind: { case: "listValue", value: { values: Array.from(v).map(toValue) } } };
  if (isCelMap(v)) return { kind: { case: "mapValue", value: { entries: Array.from(v.entries()).map(([k, x]) => ({ key: toValue(k), value: toValue(x) })) } } };
  if (isReflectMessage(v)) return { kind: { case: "objectValue", value: anyPack(v.desc, v.message) } };
  throw new Error(`unrecognised result: ${typeof v}`);
}
function lookupType(n) {
  switch (n) {
    case "int": return CelScalar.INT; case "uint": return CelScalar.UINT; case "double": return CelScalar.DOUBLE;
    case "bool": return CelScalar.BOOL; case "string": return CelScalar.STRING; case "bytes": return CelScalar.BYTES;
    case "list": return listType(CelScalar.DYN); case "map": return mapType(CelScalar.DYN, CelScalar.DYN);
    case "null_type": return CelScalar.NULL; case "type": return CelScalar.TYPE;
    default: return objectType(registry.getMessage(n));
  }
}
function fromValue(v) {
  switch (v.kind.case) {
    case "nullValue": return null;
    case "uint64Value": return celUint(v.kind.value);
    case "listValue": return celList(v.kind.value.values.map(fromValue));
    case "objectValue": { const u = anyUnpack(v.kind.value, registry); if (u === undefined) throw new Error("unknown object " + v.kind.value.typeUrl); return u; }
    case "mapValue": { const m = new Map(); for (const e of v.kind.value.entries) m.set(fromValue(e.key), fromValue(e.value)); return celMap(m); }
    case "typeValue": return lookupType(v.kind.value);
    case "enumValue": return BigInt(v.kind.value.value);
    default: return v.kind.value;
  }
}
function decls(typeEnv) {
  const funcs = [], variables = {};
  for (const d of typeEnv) {
    if (d.declKind.case === "function") {
      for (const o of d.declKind.value.overloads) {
        funcs.push(o.isInstanceFunction
          ? celMethod(d.name, protoTypeToCelType(o.params[0]), o.params.slice(1).map(protoTypeToCelType), protoTypeToCelType(o.resultType), () => null)
          : celFunc(d.name, o.params.map(protoTypeToCelType), protoTypeToCelType(o.resultType), () => null));
      }
    } else variables[d.name] = protoTypeToCelType(d.declKind.value.type);
  }
  return { funcs, variables };
}

// mode "eval": parse, plan, run with no declarations (what the library's own conformance runner does).
// mode "check": additionally the checker must accept the expression against the test's declarations
// (unless the test says disable_check), and evaluation runs in that declared environment.
export function run(t, mode) {
  const o = t.original;
  let parsed;
  try { parsed = parse(o.expr); } catch (e) { return { phase: "parse", error: e.message }; }
  const typed = o.resultMatcher.case === "typedResult";
  const withDecls = mode === "check" || typed;
  let env, checked;
  try {
    const d = withDecls ? decls(o.typeEnv) : { funcs: [], variables: {} };
    env = celEnv({ registry, namespace: o.container, funcs: [...strings, ...d.funcs], variables: d.variables });
  } catch (e) { return { phase: "check", error: "environment: " + e.message }; }
  if (typed || (mode === "check" && !o.disableCheck)) {
    try { checked = check(env, parsed); } catch (e) { return { phase: "check", error: e.message }; }
    if (typed) return { type: outputType(checked)?.toString() };
  }
  let result;
  try {
    const bindings = {};
    for (const [k, v] of Object.entries(o.bindings)) bindings[k] = fromValue(v.kind.value);
    result = plan(env, parsed)(bindings);
  } catch (e) { return { phase: "eval", error: "threw: " + e.message }; }
  if (isCelError(result)) return { phase: "eval", error: result.message };
  try { return { value: toValue(result) }; } catch (e) { return { unsupported: e.message }; }
}
