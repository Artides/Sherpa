// Shared pieces of the conformance harness: test loading, classification, comparison.
import { getConformanceSuite } from "@bufbuild/cel-spec/testdata/tests.js";
import { getTestRegistry } from "@bufbuild/cel-spec/testdata/registry.js";
import { ValueSchema } from "@bufbuild/cel-spec/cel/expr/value_pb.js";
import { create, equals } from "@bufbuild/protobuf";

export const registry = getTestRegistry();

// Files of cel-spec tests/simple/testdata that are optional extensions, not the core language.
export const EXTENSION_FILES = new Set([
  "bindings_ext", "block_ext", "encoders_ext", "math_ext", "string_ext",
  "proto2_ext", "optionals", "macros2",
]);

export function loadTests() {
  const flat = [];
  (function walk(suite, path) {
    for (const s of suite.suites) walk(s, [...path, s.name]);
    for (const t of suite.tests) {
      flat.push({
        file: path[0], section: path.slice(1).join("/"), name: t.original.name,
        id: [...path, t.original.name].join("/"), test: t,
        needsProto: needsProto(t),
      });
    }
  })(getConformanceSuite(), []);
  return flat;
}

const WKT_OK = new Set([
  "type.googleapis.com/google.protobuf.Timestamp",
  "type.googleapis.com/google.protobuf.Duration",
]);

function valueNeedsProto(v) {
  if (!v) return false;
  switch (v.kind.case) {
    case "objectValue": return !WKT_OK.has(v.kind.value.typeUrl);
    case "enumValue": return true;
    case "listValue": return v.kind.value.values.some(valueNeedsProto);
    case "mapValue": return v.kind.value.entries.some((e) => valueNeedsProto(e.key) || valueNeedsProto(e.value));
    default: return false;
  }
}
function typeNeedsProto(t) {
  if (!t) return false;
  switch (t.typeKind.case) {
    case "messageType": case "wrapper": return true;
    case "wellKnown": return t.typeKind.value === 1; // ANY
    case "listType": return typeNeedsProto(t.typeKind.value.elemType);
    case "mapType": return typeNeedsProto(t.typeKind.value.keyType) || typeNeedsProto(t.typeKind.value.valueType);
    case "type": return typeNeedsProto(t.typeKind.value);
    case "abstractType": return t.typeKind.value.parameterTypes.some(typeNeedsProto);
    default: return false;
  }
}
// A test "needs protobuf" when it cannot be stated without protobuf message types,
// enums, wrappers, Any/Struct, or message construction. Decided from the test alone,
// never from a library's behaviour. Timestamp and Duration values are NOT counted as protobuf.
export function needsProto(t) {
  const o = t.original;
  if (/TestAllTypes|NestedMessage|GlobalEnum|NestedEnum|google\.protobuf\.|cel\.expr\.conformance|\bproto[23]\b|TestRequired|Proto2ExtensionScopedMessage/.test(o.expr)) return true;
  if (o.container && /\b[A-Z]\w*\s*\{/.test(o.expr)) return true;
  for (const b of Object.values(o.bindings)) if (b.kind.case !== "value" || valueNeedsProto(b.kind.value)) return true;
  if (o.resultMatcher.case === "value" && valueNeedsProto(o.resultMatcher.value)) return true;
  if (o.resultMatcher.case === "typedResult") {
    if (valueNeedsProto(o.resultMatcher.value.result) || typeNeedsProto(o.resultMatcher.value.deducedType)) return true;
  }
  for (const d of o.typeEnv) {
    if (d.declKind.case === "ident" && typeNeedsProto(d.declKind.value.type)) return true;
    if (d.declKind.case === "function") for (const ov of d.declKind.value.overloads) {
      if (typeNeedsProto(ov.resultType) || ov.params.some(typeNeedsProto)) return true;
    }
  }
  return false;
}

function keyOrder(v) {
  const k = v?.kind;
  return `${k?.case}:${typeof k?.value === "bigint" ? k.value.toString().padStart(24, "0") : String(k?.value)}`;
}
function sortMaps(v) {
  if (!v) return;
  if (v.kind.case === "mapValue") {
    for (const e of v.kind.value.entries) { sortMaps(e.value); }
    v.kind.value.entries.sort((a, b) => (keyOrder(a.key) < keyOrder(b.key) ? -1 : keyOrder(a.key) > keyOrder(b.key) ? 1 : 0));
  } else if (v.kind.case === "listValue") v.kind.value.values.forEach(sortMaps);
}
function nanAware(a, e) {
  // equals() of protobuf-es compares doubles with ===; NaN must equal NaN for the tests.
  if (a.kind.case === "doubleValue" && e.kind.case === "doubleValue") return Number.isNaN(a.kind.value) && Number.isNaN(e.kind.value);
  return false;
}
// actualInit: init shape of cel.expr.Value; expected: cel.expr.Value message. Strict: int != uint != double.
export function valueEquals(actualInit, expected) {
  const actual = create(ValueSchema, actualInit);
  const exp = create(ValueSchema, expected);
  sortMaps(actual); sortMaps(exp);
  if (nanAware(actual, exp)) return true;
  return equals(ValueSchema, actual, exp, { registry, unpackAny: true });
}

// cel-go type string ("map(string, int)") is the reference form.
export function normType(s) {
  return String(s).replace(/</g, "(").replace(/>/g, ")").replace(/\s+/g, "")
    .replace(/\bnull_type\b/g, "null").replace(/optional_type/g, "optional").replace(/google\.protobuf\.Timestamp/g, "timestamp").replace(/google\.protobuf\.Duration/g, "duration");
}

export class Unsupported extends Error {}

// Outcome of one test for one library. `r` is what the adapter returned:
//   { phase: "parse"|"check"|"eval", error: string }   an error raised in that phase
//   { value: <cel.expr.Value init> }                    a result
//   { type: string }                                    a deduced type (typedResult tests)
export function judge(t, r) {
  const m = t.original.resultMatcher;
  if (r.unsupported) return { status: "fail", reason: "unsupported: " + r.unsupported };
  switch (m.case) {
    case "evalError":
    case "anyEvalErrors":
      if (r.error === undefined) return { status: "fail", reason: "expected an error, got a value" };
      if (r.phase === "parse") return { status: "fail", reason: "expected an evaluation error, got a parse error: " + r.error };
      return { status: "pass" };
    case "typedResult": {
      if (r.error !== undefined) return { status: "fail", reason: `${r.phase} error: ${r.error}` };
      if (normType(r.type) !== normType(t.type)) return { status: "fail", reason: `type ${r.type} != ${t.type}` };
      return { status: "pass" };
    }
    default: {
      if (r.error !== undefined) return { status: "fail", reason: `${r.phase} error: ${r.error}` };
      const expected = m.case === "value" ? m.value : create(ValueSchema, { kind: { case: "boolValue", value: true } });
      let ok;
      try { ok = r.loose ? r.loose(expected) : valueEquals(r.value, expected); }
      catch (e) { return { status: "fail", reason: "result not comparable: " + e.message }; }
      return ok ? { status: "pass" } : { status: "fail", reason: "wrong value" };
    }
  }
}
