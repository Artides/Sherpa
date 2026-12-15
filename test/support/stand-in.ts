import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runScenarios } from "../../src/core/interpreter/run.js";
import { ScriptedProvider, type ScriptedAnswer } from "../../src/core/model/scripted.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import { Workspace } from "../../src/core/workspace.js";
import { settingsDir } from "../../src/core/signing.js";
import { BRIEF, QUESTIONS } from "./notes.js";

export const REPO = join(__dirname, "..", "..");
export const EXAMPLE = join(REPO, "examples", "notes");

/** A copy of the notes sample in a temporary folder, with the stub packs unless told otherwise. */
/** An IR file of the sample as it was before it was frozen: the sample in the repository is frozen, with its generated code. */
/**
 * A file of the sample as its author first wrote it: a draft at its first version, requiring the first versions.
 * The sample itself has moved on (the feature and the composition are at 0.2.0); the tests start from the beginning.
 */
export function asDraft(yaml: string): string {
  return yaml
    .replace(/^status: frozen$/m, "status: draft")
    .replace(/^frozen:\n(?:  .*\n)+/m, "")
    .replace(/^version: 0\.2\.0$/m, "version: 0.1.0")
    .replace(/^(    version: )\^0\.2\.0$/gm, "$1^0.1.0")
    .replace(/^(?<lead>      version: )0\.2\.0$/gm, "$<lead>0.1.0");
}

/** A copy of the sample, with the approvers file of the test people signed and trusted, and its baseline from before M6a ratified. */
export function sampleCopy(options: { packs?: boolean; ir?: boolean; real?: boolean; unsigned?: boolean } = {}): string {
  const root = bareCopy(options);
  // The drafts the copy starts from, recorded as written: the chain each of them is the end of (decision 0047).
  const dir = join(root, ".sherpa", "ir");
  if (existsSync(dir)) for (const name of readdirSync(dir).filter((n) => n.endsWith(".yaml"))) recordDraft(root, join(".sherpa", "ir", name), null, "sample");
  if (!options.unsigned) ratifiedProject(root);
  return root;
}

/** Records the bytes an IR draft has now as written by `role`: what a test does to a draft stands for an engine operation. */
export function recordDraft(root: string, path: string, before: string | null, role = "test"): void {
  const text = read(join(root, path), "utf8");
  if (before !== text) record(root, path, before, text, { kind: "write", text }, { role });
}

function bareCopy(options: { packs?: boolean; ir?: boolean; real?: boolean } = {}): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-"));
  // Not the per-machine cache, which holds build products, nor what Xcode leaves beside a package.
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.swiftpm|\.build)$/.test(from) });
  for (const made of ["views", "runs", "cache", "briefs", "approvals", "findings", "tests", "reports"]) rmSync(join(root, ".sherpa", made), { recursive: true, force: true });
  rmSync(join(root, ".sherpa", "ir", "frozen"), { recursive: true, force: true });
  for (const name of readdirSync(join(root, ".sherpa", "ir"))) {
    const path = join(root, ".sherpa", "ir", name);
    writeFileSync(path, asDraft(readFileSync(path, "utf8")));
  }
  // The sample names no machine value (0082, M10 question 6, 0141): the stand-in machine's values are in this run's machine
  // settings, outside every copy. A test never downloads, and its tools are stand-ins that read neither.
  standInMachine();
  // The tests of the code side run on the sample as it is, with the real packs. Nothing generated yet.
  if (options.real) {
    rmSync(join(root, "generated"), { recursive: true, force: true });
    rmSync(join(root, ".sherpa", "packs"), { recursive: true, force: true });
    cpSync(join(REPO, "packs"), join(root, ".sherpa", "packs"), { recursive: true });
    return root;
  }
  // The tests of the spec side run on the two targets of the sample with stub packs in place of the real ones.
  for (const real of [".sherpa/packs", "generated", "native"]) rmSync(join(root, real), { recursive: true, force: true });
  for (const path of [".sherpa/config.yaml", ".sherpa/ir/app.composition.yaml"]) {
    const text = readFileSync(join(root, path), "utf8");
    if (!text.includes("targets: [ios, android]")) throw new Error(`${path} of the sample no longer says targets: [ios, android]`);
  }
  if (options.packs !== false) cpSync(join(REPO, "test", "fixtures", "packs"), join(root, ".sherpa", "packs"), { recursive: true });
  if (options.ir === false) rmSync(join(root, ".sherpa", "ir"), { recursive: true, force: true });
  return root;
}

/** This run's machine settings (M16, 0141): a simulator, a Gradle and an SDK that only the stand-in tools read. Written once. */
export function standInMachine(): void {
  if (!process.env["SHERPA_HOME"]) throw new Error("the stand-in machine is written only under this run's SHERPA_HOME");
  const path = join(settingsDir(), "machine.yaml");
  if (existsSync(path)) return;
  mkdirSync(settingsDir(), { recursive: true });
  writeFileSync(path, 'ios:\n  destination: "platform=iOS Simulator,name=stand-in"\nandroid:\n  gradle: /opt/stand-in/gradle-8.11.1/bin/gradle\n  sdk: /opt/stand-in/android-sdk\n');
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
    .map((name) => ({ name, yaml: asDraft(readFileSync(join(dir, name), "utf8")) }));
}

/** The sample's IR files of one kind, as the IR writer returns them: a feature without its scenarios. */
export function writtenFiles(kind: string): { name: string; yaml: string }[] {
  return sampleIrFiles()
    .filter((f) => f.name.endsWith(`.${kind}.yaml`))
    .map((f) => {
      if (kind !== "feature") return f;
      // The block of the scenarios, up to the next top-level key, becomes an empty list: the rest keeps its bytes.
      return { name: f.name, yaml: f.yaml.replace(/^scenarios:\n(?:(?:[ -].*)?\n)*/m, "scenarios: []\n\n") };
    });
}

/** The sample's scenarios, which the scenario writer of the stand-in proposes. */
export function sampleScenarios(): Record<string, unknown>[] {
  const feature = sampleIrFiles().find((f) => f.name.endsWith(".feature.yaml"))!;
  return (parse(feature.yaml) as { scenarios: Record<string, unknown>[] }).scenarios;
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
      case "interview.readback": {
        // One point per answer since the last read-back, citing it, as a careful interviewer reads back (0081).
        const lines = data[0]!.text.split("\n").filter((l) => /^\[\d+\] /.test(l));
        const last = lines.map((l) => / interviewer \(read-back\):/.test(l)).lastIndexOf(true);
        const answers = lines.slice(last + 1).filter((l, i, all) => / developer:/.test(l) && i > 0 && / interviewer:/.test(all[i - 1]!));
        return { label, output: { points: answers.map((l) => ({ statement: l.replace(/^\[\d+\] developer: /, "").slice(0, 120), turns: [Number(/^\[(\d+)\]/.exec(l)![1])] })) } };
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
        return { label, output: { subjects: [] } };
      case "g2.risk":
      case "g3.risk":
        return { label, output: { findings: [] } };
      case "g2.coverage":
        return { label, output: { covered: true, elements: [rest[0]!], place: rest[0]!, reason: "The file specifies it." } };
      case "g2.probe": {
        const ws = Workspace.load(root);
        const file = ws.file(rest[0]!)!;
        const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({
          scenario: r.id,
          steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })),
        }));
        return { label, output: { guesses: [], predictions } };
      }
      case "ir.write":
        // One kind at a time, as the writer asks (0056); the feature with no scenarios, which the scenario writer writes.
        return { label, output: { files: writtenFiles(rest[1]!) } };
      case "scenario.propose":
        return { label, output: { scenarios: sampleScenarios().map(toFlat) } };
      case "cross.platform":
        // An edit the frozen specification holds (S2-07): the stand-in finds nothing a user notices, so the flow goes on as before.
        return { label, output: { adds: false, behaviour: "", proposal: { words: "", mapping: [] }, gap: { what: "", extension: "" } } };
      case "diff.read": {
        // A careful diff reader (M8): one question on each line the diff adds that sets a value, citing it; with no diff, one on the intent.
        const diff = data.find((d) => d.source === "diff")?.text;
        if (diff === undefined) return { label, output: { questions: [{ question: "What should a user notice once this change is made?", options: ["Nothing: the app behaves as before", "Something new, which I will describe"], default: "Nothing: the app behaves as before", about: [], cites: [] }] } };
        const cites: string[] = [];
        let [path, line] = ["", 0];
        for (const t of diff.split("\n")) {
          if (t.startsWith("+++ ")) path = t.slice(4).replace(/^b\//, "");
          else if (t.startsWith("@@ ")) line = Number(/\+(\d+)/.exec(t)![1]);
          else if (t.startsWith("+")) (/^\+\s*\w+ = /.test(t) && cites.push(`${path}:${line}`), line++);
          else if (t.startsWith(" ")) line++;
        }
        return { label, output: { questions: cites.map((cite) => ({ question: "When this happens, a value the user typed or sees changes in a way the specification does not say: is that what you want?", options: ["Yes, keep it", "No, it is a mistake"], default: "No, it is a mistake", about: [], cites: [cite] })) } };
      }
    }
    return undefined;
  });
}

export const NOW = () => new Date("2026-12-10T10:00:00.000Z");

import { readFileSync as read, writeFileSync as write } from "node:fs";
import { parse, stringify } from "yaml";
import { toFlat } from "../../src/core/spec/scenarios.js";
import * as api from "../../src/core/api.js";
import { approveAs, freezeAs, ratifiedProject } from "./signers.js";
import { record } from "../../src/core/ir/operations.js";

/** Changes a YAML file of a sample copy through its parsed form. */
export function edit(root: string, path: string, change: (data: any) => void): void {
  const full = join(root, path);
  const before = read(full, "utf8");
  const data = parse(before);
  change(data);
  write(full, stringify(data, { lineWidth: 0 }));
  // An IR draft changed by a test is changed as an engine operation would change it; `handEdit` changes it outside the engine.
  if (/^\.sherpa\/ir\/[^/]+\.yaml$/.test(path) && data?.status !== "frozen") recordDraft(root, path, before);
}

/** Changes an IR file outside the engine, as a person with an editor would. */
export function handEdit(root: string, path: string, change: (data: any) => void): void {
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

/** A sample copy with the brief written and confirmed at G1. */
export async function briefed(override?: Override, options: { packs?: boolean; real?: boolean } = {}): Promise<api.Session & { provider: ScriptedProvider }> {
  const root = sampleCopy(options);
  const provider = standIn(root, override);
  const session = { root, provider, runId: "test", now: NOW };
  await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
  await approveAs(session, "G1", "notes");
  return session;
}

/** Green-lights and freezes the IR files named, in order, as a flow's green light would. */
export async function freeze(session: api.Session, ...ids: string[]): Promise<void> {
  for (const id of ids) {
    await approveAs(session, "G2", id);
    const { result } = await freezeAs(session, id);
    if (result.status !== "pass") throw new Error(`${id} did not freeze: ${JSON.stringify(result.layers.at(-1))}`);
  }
}

