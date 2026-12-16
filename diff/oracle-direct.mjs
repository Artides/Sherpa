// The oracle's functions its probe does not expose (S7-R3, 0205): read from its compiled modules in target/oracle/dist,
// never changed. Answers probe-shaped lines on stdin, one JSON answer per line, as `sherpa __probe` does. Arguments are
// ignored (the harness passes `__probe`). Deleted at the cutover with the probe.
import { createInterface } from "node:readline";

const core = new URL("../target/oracle/dist/core/", import.meta.url);
const load = (path) => import(new URL(path, core).href);
const { Workspace } = await load("workspace.js");
const { runScenarios } = await load("interpreter/run.js");
const { mutantsOf, mutationReport } = await load("interpreter/mutate.js");
const { viewVectors } = await load("interpreter/views.js");
const { computeOracles, oracleProblems } = await load("interpreter/oracle.js");
const { toMarkdown } = await load("projections/markdown.js");
const { buildWalks, walkSelfTest } = await load("interpreter/walks.js");

const VERBS = {
  "interpreter.run": (ws, file) => runScenarios(ws, file),
  mutants: (_ws, file) => mutantsOf(file).map((m) => ({ id: m.id, path: m.path, change: m.change })),
  mutation: (ws, file) => mutationReport(ws, file),
  views: (ws, file) => viewVectors(ws, file),
  markdown: (_ws, file) => toMarkdown(file),
  "walks.selftest": (ws, file) => walkSelfTest(ws, file, buildWalks(ws, file)),
  "oracle.problems": (ws, file) => oracleProblems(ws, file),
  "oracle.compute": (ws, file) => computeOracles(ws, file),
};

const workspaces = new Map();
for await (const line of createInterface({ input: process.stdin })) {
  if (!line.trim()) continue;
  let id = null;
  try {
    const request = JSON.parse(line);
    id = request.id ?? null;
    const verb = VERBS[request.verb];
    if (!verb) throw new Error(`the probe has no verb ${String(request.verb)}`);
    if (!workspaces.has(request.root)) workspaces.set(request.root, Workspace.load(request.root));
    const ws = workspaces.get(request.root);
    const file = ws.file(request.ir);
    if (!file) throw new Error(`there is no IR ${request.ir} in ${request.root}`);
    process.stdout.write(`${JSON.stringify({ id, ok: true, result: verb(ws, file) })}\n`);
  } catch (error) {
    process.stdout.write(`${JSON.stringify({ id, ok: false, error: error.message })}\n`);
  }
}
