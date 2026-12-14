// D1 on a clean clone (decision 0071): what `generate` would write and call on every target of a project, computed with no
// model and no tool, its drift, and the replay of its drafts. Exits 1 when anything would change. CI runs it on a second clone
// of the commit, so that nothing ignored or untracked (a unit cache, a run log) can help.
//
//   npx tsx scripts/replay.ts [--root examples/notes]
import { resolve } from "node:path";
import { replayRun } from "../src/core/api.js";

const at = process.argv.indexOf("--root");
const root = resolve(at >= 0 ? process.argv[at + 1]! : ".");
const result = replayRun(root);
for (const t of result.targets) {
  const said = [
    ...t.wouldWrite.map((p) => `would write ${p}`),
    ...t.wouldRemove.map((p) => `would remove ${p}`),
    ...t.wouldCall.map((p) => `would call a model for ${p}`),
    ...t.wouldRevalidate.map((p) => `would check again ${p}`),
  ];
  console.log(`${t.target}: ${said.length === 0 ? "0 writes, 0 calls" : said.join("; ")}`);
}
for (const e of result.drift) console.log(`drift: ${e.path} ${e.state}`);
for (const f of result.provenance.files.filter((x) => !x.ok)) console.log(`replay: ${JSON.stringify(f)}`);
console.log(result.ok ? "replay: ok" : "replay: FAILED");
process.exit(result.ok ? 0 : 1);
