// Compares this harness's buf-eval failures with the expected-failure list of cel-es's own
// conformance runner (repos/cel-es/packages/cel/src/conformance.test.ts).
import { readFileSync } from "node:fs";
const src = readFileSync(new URL("../repos/cel-es/packages/cel/src/conformance.test.ts", import.meta.url), "utf8");
const body = src.slice(src.indexOf("createPathFilter(["), src.indexOf("]);\n\nrunTestSuite")).replace(/\/\/.*$/gm, "").replace(/\/\*[\s\S]*?\*\//g, "");
const paths = [...body.matchAll(/\[\s*((?:"[^"]*"\s*,?\s*)+)\]/g)].map((m) => [...m[1].matchAll(/"([^"]*)"/g)].map((x) => x[1]).join("/") + "/");
const rows = JSON.parse(readFileSync(new URL("../results/buf-eval.json", import.meta.url)));
const listed = (id) => paths.some((p) => (id + "/").startsWith(p));
const inList = rows.filter((r) => listed(r.id));
const fails = rows.filter((r) => r.status === "fail");
console.log("entries in cel-es's own expected-failure list:", paths.length, "-> tests covered:", inList.length);
const byFile = {}; for (const r of inList) byFile[r.file] = (byFile[r.file] || 0) + 1; console.log("  per file:", byFile);
console.log("failures in this harness (buf-eval):", fails.length);
console.log("  failing here but NOT in their list:", fails.filter((r) => !listed(r.id)).map((r) => r.id + " :: " + r.reason.slice(0, 80)));
console.log("  in their list but passing here:", inList.filter((r) => r.status === "pass").map((r) => r.id));
