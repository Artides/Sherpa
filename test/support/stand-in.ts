import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runScenarios } from "../../src/core/interpreter/run.js";
import { ScriptedProvider, type ScriptedAnswer } from "../../src/core/model/scripted.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import { Workspace } from "../../src/core/workspace.js";
import { BRIEF, QUESTIONS } from "./notes.js";

export const REPO = join(__dirname, "..", "..");
export const EXAMPLE = join(REPO, "examples", "notes");

/** A copy of the notes sample in a temporary folder, with the stub packs unless told otherwise. */
export function sampleCopy(options: { packs?: boolean; ir?: boolean } = {}): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-"));
  cpSync(EXAMPLE, root, { recursive: true });
  for (const made of ["views", "runs", "cache", "briefs", "approvals", "findings", "tests", "reports"]) rmSync(join(root, ".sherpa", made), { recursive: true, force: true });
  if (options.packs !== false) cpSync(join(REPO, "test", "fixtures", "packs"), join(root, ".sherpa", "packs"), { recursive: true });
  if (options.ir === false) rmSync(join(root, ".sherpa", "ir"), { recursive: true, force: true });
  return root;
}

/** The data elements of a prompt: what the engine quoted, by source. */
export function dataOf(call: ProviderCall): { source: string; text: string }[] {
  const texts = [...call.system.map((p) => p.text), ...call.messages.map((m) => (typeof m.content === "string" ? m.content : ""))].join("\n");
  return [...texts.matchAll(/<data source=("(?:[^"\\]|\\.)*") hash="[^"]*">\n([\s\S]*?)\n<\/data>/g)].map((m) => ({ source: JSON.parse(m[1]!) as string, text: m[2]! }));
}

/** The IR files of the sample as a writer returns them: drafts, without what only the engine writes. */
export function sampleIrFiles(): { name: string; yaml: string }[] {
  const dir = join(EXAMPLE, ".sherpa", "ir");
  return readdirSync(dir)
    .filter((name) => name.endsWith(".yaml"))
    .sort()
    .map((name) => ({ name, yaml: readFileSync(join(dir, name), "utf8") }));
}

export type Override = (call: ProviderCall) => ScriptedAnswer | undefined;

/**
 * A stand-in for the models, for tests: it answers each call the way a careful model would on the notes sample.
 * It finds its quotes in the sources the prompt carries, and it predicts scenarios with the reference interpreter.
 * `override` answers first, to seed a defect.
 */
export function standIn(root: string, override?: Override): ScriptedProvider {
  return new ScriptedProvider([], (call) => {
    const special = override?.(call);
    if (special) return special;
    const label = call.label;
    const data = dataOf(call);
    const [kind, ...rest] = label.split(":");
    switch (kind) {
      case "interview.turn": {
        const asked = (data[0]?.text.match(/\] interviewer:/g) ?? []).length;
        return { label, output: asked < QUESTIONS.length ? { done: false, question: QUESTIONS[asked] } : { done: true, question: "" } };
      }
      case "interview.brief":
        return { label, output: BRIEF };
      case "g1.contradictions":
        return { label, output: { contradictions: [] } };
      case "g1.trace":
      case "g2.trace": {
        const source = data.at(-1)!.text;
        return { label, output: { supported: true, quote: source.slice(0, 60), reason: "The source says it." } };
      }
      case "g2.fact":
        return { label, output: { verdict: "supported", quote: data.at(-1)!.text.slice(0, 60), reason: "The excerpt says it." } };
      case "g2.rule":
        return { label, output: { violations: [] } };
      case "g2.coverage":
        return { label, output: { covered: true, elements: [rest[0]!], reason: "The file specifies it." } };
      case "g2.probe": {
        const ws = Workspace.load(root);
        const file = ws.file(rest[0]!)!;
        const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({
          scenario: r.id,
          steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec) => ({ screen: rec.screen, state: rec.state })),
        }));
        return { label, output: { guesses: [], predictions } };
      }
      case "ir.write":
        return { label, output: { files: sampleIrFiles() } };
    }
    return undefined;
  });
}

export const NOW = () => new Date("2026-12-10T10:00:00.000Z");

import { readFileSync as read, writeFileSync as write } from "node:fs";
import { parse, stringify } from "yaml";
import * as api from "../../src/core/api.js";

/** Changes a YAML file of a sample copy through its parsed form. */
export function edit(root: string, path: string, change: (data: any) => void): void {
  const full = join(root, path);
  const data = parse(read(full, "utf8"));
  change(data);
  write(full, stringify(data, { lineWidth: 0 }));
}

export const IR = (name: string) => join(".sherpa", "ir", `${name}.yaml`);

/** The rule IDs the deterministic checks report on a sample copy. */
export function rulesOf(root: string): string[] {
  return api.irCheck(root).diagnostics.map((d) => d.ruleId);
}

/** A sample copy with the brief written and approved at G1. */
export async function briefed(override?: Override, options: { packs?: boolean } = {}): Promise<api.Session & { provider: ScriptedProvider }> {
  const root = sampleCopy(options);
  const provider = standIn(root, override);
  const session = { root, provider, runId: "test", now: NOW };
  await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
  await api.gateApprove(session, "G1", "notes", "sample developer");
  return session;
}

/** Approves and freezes the IR files named, in order. */
export async function freeze(session: api.Session, ...ids: string[]): Promise<void> {
  for (const id of ids) {
    await api.gateApprove(session, "G2", id, "sample developer");
    const { result } = await api.irFreeze(session, id);
    if (result.status !== "pass") throw new Error(`${id} did not freeze: ${JSON.stringify(result.layers.at(-1))}`);
  }
}
