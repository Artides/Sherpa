// Practical probe. node harness/probe.mjs
import util from "node:util";
const show = (label, f) => {
  let s;
  try { s = util.inspect(f(), { depth: 4, breakLength: 140 }); }
  catch (e) { s = `THROWS ${e.constructor.name}: ${String(e.message).split("\n")[0]}` + (e.range ? ` | code=${e.code} range=${JSON.stringify(e.range)}` : ""); }
  console.log(`  ${label}\n      ${s.split("\n").slice(0, 6).join("\n      ")}`);
};
const OK = "note.title.size() > 0 && note.title.size() <= 120";
const BAD = "note.title + 1";

console.log("=== @bufbuild/cel");
{
  const { parse, plan, run, celEnv, isCelError, mapType, CelScalar, celFunc } = await import("@bufbuild/cel");
  const { check, outputType } = await import("../node_modules/@bufbuild/cel/dist/esm/check.js");
  const pub = await import("@bufbuild/cel");
  show("public export named check?", () => "check" in pub);
  const env = celEnv({ variables: { note: mapType(CelScalar.STRING, CelScalar.STRING), n: CelScalar.INT } });
  show("(a) internal check(OK)", () => outputType(check(env, parse(OK))).toString());
  show("(a) internal check(BAD)", () => outputType(check(env, parse(BAD))).toString());
  show("(a) internal check('n')  [ident only]", () => outputType(check(env, parse("n"))).toString());
  show("(a) internal check('n + 1')", () => outputType(check(env, parse("n + 1"))).toString());
  show("(a) plan(BAD) at plan time", () => typeof plan(env, parse(BAD)));
  show("(a) BAD evaluated -> runtime error value", () => { const r = plan(env, parse(BAD))({ note: new Map([["title", "x"]]), n: 1n }); return { isCelError: isCelError(r), message: r.message, exprId: r.exprId }; });
  show("    position of that exprId via parse().sourceInfo.positions", () => { const p = parse(BAD); const r = plan(env, p)({ note: new Map([["title", "x"]]), n: 1n }); return { exprId: r.exprId, offset: p.sourceInfo?.positions?.[String(r.exprId)] }; });
  show("(b) OK with plain object", () => run(OK, { note: { title: "Hello" } }));
  show("(b) OK with Map", () => run(OK, { note: new Map([["title", "Hello"]]) }));
  show("(b) nested plain objects/arrays", () => run("order.lines.all(l, l.qty > 0) && order.lines[0].sku == 'a'", { order: { lines: [{ sku: "a", qty: 2n }] } }));
  show("(c) 1 + 1", () => run("1 + 1"));
  show("(c) 1.5 + 1.0", () => run("1.5 + 1.0"));
  show("(c) 2u", () => run("2u"));
  show("(c) x + 1 with x = 1 (JS number)", () => { const r = run("x + 1", { x: 1 }); return isCelError(r) ? "CelError: " + r.message : r; });
  show("(c) x + 1 with x = 1n", () => run("x + 1", { x: 1n }));
  show("(c) [1,2].map(x, x*2)", () => run("[1,2].map(x, x*2)"));
  show("(c) {'a': 1}", () => run("{'a': 1}"));
  show("(c) timestamp/duration", () => [run("timestamp('2024-01-01T00:00:00Z')"), run("duration('90s')")]);
  show("(d) custom function", () => run("twice(21)", {}, { funcs: [celFunc("twice", [CelScalar.INT], CelScalar.INT, (x) => x * 2n)] }));
  show("(d) same input twice equal", () => { const f = plan(celEnv(), parse("[3,1,2].map(x, x * 2)")); return util.inspect(f()) === util.inspect(f()); });
  show("    parse error", () => parse("1 + + "));
  show("    unknown variable (no declarations)", () => { const r = run("nope + 1"); return isCelError(r) ? "CelError: " + r.message : r; });
  show("    undeclared variable with declared env, at plan time", () => typeof plan(env, parse("nope + 1")));
}

console.log("\n=== @marcbachmann/cel-js");
{
  const { Environment, evaluate } = await import("@marcbachmann/cel-js");
  const env = new Environment().registerVariable({ name: "note", schema: { title: "string" } });
  const envMap = new Environment().registerVariable("note", "map<string, string>");
  show("(a) check(OK), schema", () => env.check(OK));
  show("(a) check(BAD), schema", () => { const r = env.check(BAD); return { valid: r.valid, name: r.error?.name, code: r.error?.code, summary: r.error?.summary, range: r.error?.range }; });
  show("(a) check(OK), map<string,string>", () => envMap.check(OK));
  show("(a) check(BAD), map<string,string>", () => { const r = envMap.check(BAD); return { valid: r.valid, code: r.error?.code, summary: r.error?.summary, range: r.error?.range }; });
  show("(a) unknown field note.titel, schema", () => { const r = env.check("note.titel == 'x'"); return { valid: r.valid, type: r.type, code: r.error?.code, summary: r.error?.summary, range: r.error?.range }; });
  show("(a) undeclared variable", () => { const r = env.check("other > 1"); return { valid: r.valid, code: r.error?.code, summary: r.error?.summary, range: r.error?.range }; });
  show("(a) result types", () => ["note.title", "note.title.size()", "[note.title]", "{'k': 1.5}", "1u", "timestamp('2024-01-01T00:00:00Z')"].map((e) => env.check(e).type));
  show("(b) OK with plain object", () => env.evaluate(OK, { note: { title: "Hello" } }));
  show("(b) wrong runtime type for declared field", () => env.evaluate(OK, { note: { title: 5 } }));
  show("(b) nested plain objects/arrays (undeclared = dyn)", () => evaluate("order.lines.all(l, l.qty > 0) && order.lines[0].sku == 'a'", { order: { lines: [{ sku: "a", qty: 2n }] } }));
  show("(c) 1 + 1", () => evaluate("1 + 1"));
  show("(c) 1.5 + 1.0", () => evaluate("1.5 + 1.0"));
  show("(c) 2u", () => evaluate("2u"));
  show("(c) x + 1 with x = 1 (JS number, dyn)", () => evaluate("x + 1", { x: 1 }));
  show("(c) x + 1 with x = 1 (JS number, declared int)", () => new Environment().registerVariable("x", "int").evaluate("x + 1", { x: 1 }));
  show("(c) x + 1 with x = 1n", () => evaluate("x + 1", { x: 1n }));
  show("(c) [1,2].map(x, x*2)", () => evaluate("[1,2].map(x, x*2)"));
  show("(c) {'a': 1}", () => evaluate("{'a': 1}"));
  show("(c) {1: 'a'} (int keys)", () => evaluate("{1: 'a'}"));
  show("(c) timestamp/duration", () => [evaluate("timestamp('2024-01-01T00:00:00Z')"), evaluate("duration('90s')")]);
  show("(c) [1, 'a'] default options", () => evaluate("[1, 'a']"));
  show("(d) custom function", () => new Environment().registerFunction("twice(int): int", (x) => x * 2n).evaluate("twice(21)"));
  show("(d) custom function, check result type", () => new Environment().registerFunction("twice(int): int", (x) => x * 2n).check("twice(21) > 1"));
  show("(d) same input twice equal", () => { const f = new Environment().parse("[3,1,2].map(x, x * 2)"); return util.inspect(f()) === util.inspect(f()); });
  show("    parse error", () => env.parse("1 + + "));
  show("    runtime error", () => evaluate("1 / 0"));
}

console.log("\n=== cel-js (ChromeGG)");
{
  const { evaluate, parse } = await import("cel-js");
  show("(a) type checker", () => "none: the package exports only parse and evaluate");
  show("(a) BAD evaluated", () => evaluate(BAD, { note: { title: "x" } }));
  show("(b) OK with plain object", () => evaluate(OK, { note: { title: "Hello" } }));
  show("(c) 1 + 1", () => evaluate("1 + 1"));
  show("(c) 1.5 + 1.0", () => evaluate("1.5 + 1.0"));
  show("(c) 2u", () => evaluate("2u"));
  show("(c) 9007199254740993 (above 2^53)", () => evaluate("9007199254740993"));
  show("(d) custom function", () => evaluate("twice(21)", {}, { twice: (x) => x * 2 }));
  show("    parse error", () => parse("1 + + "));
}
