import { stringify } from "yaml";
import { runScenarios } from "../interpreter/run.js";
import { apply } from "../ir/operations.js";
import { validateIrText } from "../ir/validate.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { OUTPUT, contextProblems, scenarioSchemaText, toScenario, vocabularyOf, ContextRefused } from "../spec/scenarios.js";
import { asArray, sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { refuseReaderContext } from "./change.js";

/**
 * E1's expectations (plan 4.2): an expectation held aside is turned into a scenario by the scenario writer in a new context, and
 * run on the frozen IR. E1's table per change went with `e1.table` (S2-01, OD-25 move 3).
 */

/** The scenario writer on one expectation, in a context of its own: the expectation and the IR's vocabulary, nothing else. */
export async function transcribe(runner: ModelRunner, root: string, irId: string, text: string): Promise<{ scenarios: Obj[]; refused: string[] }> {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file || file.kind !== "feature") throw new Error(`${irId} is not a feature`);
  const context = [
    `An expectation a person wrote, in their words. Write it as one scenario, or as none when the vocabulary cannot say it:\n\n${quoted("expectation", text)}`,
    `The vocabulary of ${file.id} ${file.version}: what a scenario may name.\n\n${quoted("vocabulary", stringify(vocabularyOf(ws, file), { lineWidth: 0 }))}`,
  ].join("\n\n");
  const problems = contextProblems(context);
  if (problems.length > 0) throw new ContextRefused(problems.join("; "));
  refuseReaderContext(root, context, "the scenario writer");
  const reply = await runner.call<{ scenarios: Obj[] }>({
    role: "scenarioWriter",
    label: `expect.transcribe:${irId}:${sha256(text).slice(7, 19)}`,
    ir: irId,
    system: [{ text: `${prompt("scenario-writer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}\n\nThe schema of a scenario:\n\n${quoted("scenario.schema", scenarioSchemaText())}`, cache: true }],
    messages: [{ role: "user", content: context }],
    output: { schema: OUTPUT },
  });
  const scenarios: Obj[] = [];
  const refused: string[] = [];
  for (const raw of asArray<Obj>(reply.output?.scenarios)) {
    const s = toScenario(raw);
    const wrong = validateIrText(apply(file.source.text, { kind: "set", by: "scenario", set: [{ path: ["scenarios"], value: [s] }] })!, file.path).filter((d) => d.severity === "error" && d.message.startsWith("/scenarios/0"));
    if (wrong.length > 0) refused.push(`${s["id"]}: ${wrong.map((d) => d.message).join("; ")}`);
    else scenarios.push(s);
  }
  return { scenarios, refused };
}

/** Transcribed expectations on the frozen IR, in the interpreter: each passes or fails, with why. */
export function checkExpectations(root: string, irId: string, scenarios: Obj[]): { ir: string; version: string; results: { id: string; ok: boolean; failure?: string }[] } {
  const ws = Workspace.load(root);
  const working = ws.file(irId);
  if (!working) throw new Error(`there is no IR ${irId}`);
  const frozen = working.data["status"] === "frozen" ? working : ws.previousFrozen(irId, working.version);
  if (!frozen) throw new Error(`${irId} has no frozen version`);
  let results: { id: string; ok: boolean; failure?: string }[];
  try {
    results = runScenarios(ws, { ...frozen, data: { ...frozen.data, scenarios } }).map((r) => ({ id: r.id, ok: r.ok, ...(r.failure ? { failure: `step ${r.failure.step}: ${r.failure.message}` } : {}) }));
  } catch (error) {
    results = scenarios.map((s) => ({ id: String(s["id"]), ok: false, failure: (error as Error).message }));
  }
  return { ir: irId, version: frozen.version, results };
}
