// node harness/run.mjs            runs every library in every mode, writes results/*.json, prints tables
// node harness/run.mjs --fails N  also lists the first N failures per library in the core subset
import { writeFileSync, mkdirSync } from "node:fs";
import { loadTests, judge, EXTENSION_FILES } from "./common.mjs";
import * as buf from "./adapter-buf.mjs";
import * as marc from "./adapter-marc.mjs";
import * as chromegg from "./adapter-chromegg.mjs";

const out = new URL("../results/", import.meta.url);
mkdirSync(out, { recursive: true });
const tests = loadTests();
const runs = [
  { id: "buf-eval", lib: buf, mode: "eval" }, { id: "buf-check", lib: buf, mode: "check" },
  { id: "marc-eval", lib: marc, mode: "eval" }, { id: "marc-check", lib: marc, mode: "check" },
  { id: "chromegg-eval-loose", lib: chromegg, mode: "eval" },
];
const nFails = process.argv.includes("--fails") ? Number(process.argv[process.argv.indexOf("--fails") + 1]) : 0;
const files = [...new Set(tests.map((t) => t.file))].sort();
const summary = {};
for (const r of runs) {
  const rows = tests.map((t) => {
    let res;
    try { res = judge(t.test, r.lib.run(t.test, r.mode)); }
    catch (e) { res = { status: "fail", reason: "harness/adapter exception: " + e.message }; }
    return { id: t.id, file: t.file, needsProto: t.needsProto, ext: EXTENSION_FILES.has(t.file), expr: t.test.original.expr, ...res };
  });
  writeFileSync(new URL(`${r.id}.json`, out), JSON.stringify(rows, null, 1));
  summary[r.id] = rows;
}
const count = (rows, f) => { const s = rows.filter(f); return { n: s.length, pass: s.filter((x) => x.status === "pass").length }; };
const pct = (c) => (c.n ? ((100 * c.pass) / c.n).toFixed(1) + "%" : "-");
const cell = (c) => `${c.pass}/${c.n}`.padStart(9);

console.log(`Tests: ${tests.length} (cel-spec simple conformance as shipped in @bufbuild/cel-spec)`);
console.log(`  proto-free: ${tests.filter((t) => !t.needsProto).length}, core files & proto-free: ${tests.filter((t) => !t.needsProto && !EXTENSION_FILES.has(t.file)).length}\n`);
console.log("TOTALS".padEnd(22) + "all".padStart(16) + "proto-free".padStart(18) + "core proto-free".padStart(20) + "needs-proto".padStart(16));
for (const r of runs) {
  const rows = summary[r.id];
  const a = count(rows, () => true), b = count(rows, (x) => !x.needsProto), c = count(rows, (x) => !x.needsProto && !x.ext), d = count(rows, (x) => x.needsProto);
  console.log(r.id.padEnd(22) + [a, b, c, d].map((x) => `${cell(x)} ${pct(x).padStart(6)}`).join(" "));
}
for (const scope of ["proto-free", "needs-proto"]) {
  console.log(`\nPER FILE, ${scope} tests (pass/total)`);
  console.log("file".padEnd(18) + runs.map((r) => r.id.padStart(20)).join(""));
  for (const f of files) {
    const line = runs.map((r) => count(summary[r.id], (x) => x.file === f && x.needsProto === (scope === "needs-proto")));
    if (!line[0].n) continue;
    console.log((f + (EXTENSION_FILES.has(f) ? "*" : "")).padEnd(18) + line.map((c) => cell(c).padStart(20)).join(""));
  }
}
console.log("(* = extension file, not core language)");
if (nFails) for (const r of runs) {
  console.log(`\nFAILURES ${r.id} (core, proto-free), first ${nFails}`);
  for (const x of summary[r.id].filter((x) => x.status === "fail" && !x.needsProto && !x.ext).slice(0, nFails))
    console.log(`  ${x.id}\n      ${JSON.stringify(x.expr).slice(0, 110)}  -> ${String(x.reason).split("\n")[0].slice(0, 150)}`);
}
