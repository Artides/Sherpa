// node harness/reasons.mjs <run-id> [scope: core|all] [N]  -> failure reasons grouped, most common first
import { readFileSync } from "node:fs";
const [id, scope = "core", n = "25"] = process.argv.slice(2);
const rows = JSON.parse(readFileSync(new URL(`../results/${id}.json`, import.meta.url)));
const g = new Map();
for (const x of rows) {
  if (x.status !== "fail") continue;
  if (scope === "core" && (x.needsProto || x.ext)) continue;
  const key = String(x.reason).split("\n")[0].replace(/'[^']*'|"[^"]*"|`[^`]*`/g, "'…'").replace(/\d+/g, "N").slice(0, 90);
  if (!g.has(key)) g.set(key, []);
  g.get(key).push(x);
}
for (const [k, v] of [...g].sort((a, b) => b[1].length - a[1].length).slice(0, Number(n)))
  console.log(String(v.length).padStart(4), k, "\n       e.g.", v[0].id, "::", JSON.stringify(v[0].expr).slice(0, 90));
