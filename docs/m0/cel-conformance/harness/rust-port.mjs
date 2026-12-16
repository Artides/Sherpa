// The conformance subset of S7-R2 (0201): the cel-spec "simple" tests that need no protobuf message, no container and only
// bindings the IR's types can hold, as probe requests (cel.check and cel.eval). Both engines answer them and the answers
// are compared:
//
//   node harness/rust-port.mjs > requests.jsonl
//   node <ts-oracle>/dist/cli/main.js __probe < requests.jsonl > oracle.jsonl
//   target/release/sherpa __probe < requests.jsonl > rust.jsonl
import { getConformanceSuite } from "@bufbuild/cel-spec/testdata/tests.js";
const WKT = { "type.googleapis.com/google.protobuf.Timestamp": "timestamp", "type.googleapis.com/google.protobuf.Duration": "duration" };
const proto = /TestAllTypes|NestedMessage|GlobalEnum|NestedEnum|google\.protobuf\.|cel\.expr\.conformance|\bproto[23]\b|TestRequired|Proto2ExtensionScopedMessage/;
function json(v) {
  const k = v.kind;
  switch (k.case) {
    case "int64Value": { const n = Number(k.value); if (!Number.isSafeInteger(n)) throw 0; return n; }
    case "doubleValue": if (!Number.isFinite(k.value)) throw 0; return k.value;
    case "stringValue": return k.value;
    case "boolValue": return k.value;
    case "nullValue": return null;
    case "bytesValue": return Buffer.from(k.value).toString("base64");
    case "listValue": return k.value.values.map(json);
    case "mapValue": { const o = {}; for (const e of k.value.entries) { if (e.key.kind.case !== "stringValue") throw 0; o[e.key.kind.value] = json(e.value); } return o; }
    default: throw 0;
  }
}
function typed(v) {
  const k = v.kind;
  const prim = { int64Value: "int", doubleValue: "double", stringValue: "string", boolValue: "bool", bytesValue: "bytes" }[k.case];
  if (prim) return [prim, json(v)];
  if (k.case === "objectValue") {
    const t = WKT[k.value.typeUrl]; if (!t) throw 0;
    throw 0; // a timestamp or duration packed in an Any is not decoded here
  }
  return ["unit", json(v)];
}
const out = [];
let id = 0, skipped = 0, total = 0;
(function walk(suite, path) {
  for (const s of suite.suites) walk(s, [...path, s.name]);
  for (const t of suite.tests) {
    total++;
    const o = t.original;
    if (proto.test(o.expr) || o.container) { skipped++; continue; }
    const scope = {}, values = {};
    try {
      for (const [name, b] of Object.entries(o.bindings)) {
        if (b.kind.case !== "value") throw 0;
        const [ty, v] = typed(b.kind.value);
        scope[name] = ty; values[name] = v;
      }
      for (const d of o.typeEnv) {
        if (d.declKind.case !== "ident") throw 0;
        if (!(d.name in scope)) throw 0;
      }
    } catch { skipped++; continue; }
    const name = [...path, o.name].join("/");
    out.push(JSON.stringify({ id: id++, name, verb: "cel.check", expr: o.expr, scope }));
    out.push(JSON.stringify({ id: id++, name, verb: "cel.eval", expr: o.expr, scope, values }));
  }
})(getConformanceSuite(), []);
process.stdout.write(out.map((l) => l.replaceAll("\u2028", "\\u2028").replaceAll("\u2029", "\\u2029")).join("\n") + "\n");
process.stderr.write(`${total} tests, ${out.length / 2} kept, ${skipped} need protobuf, a container or a binding type the IR has not\n`);
