import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import { gzipSync } from "node:zlib";
import { parse as parseYaml, stringify as stringifyYaml } from "yaml";
import { dirname, join, resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { flowAnswer, flowConfirm, flowGreenLight, flowNext, flowStart, flowStatus } from "../src/core/flow/flow.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import type { ScriptedAnswer } from "../src/core/model/scripted.js";
import type { Provider, ProviderCall } from "../src/core/model/types.js";
import { jsonLines, setBeforeRename } from "../src/core/store.js";
import { Workspace } from "../src/core/workspace.js";
import { fakeTools, frozenSample, writtenFrom, type FakeTools } from "./support/code-side.js";
import { OWNER, approveAs } from "./support/signers.js";
import { NOW, freeze, sampleCopy, standIn } from "./support/stand-in.js";

/**
 * Everything resumes (S1-00, P-B): each long step of a flow is stopped at a model call or at a write, as a crash would stop it,
 * then the flow goes on (`flow.next`, or the person's act again). The end must be the one of a run nobody stopped: the same
 * files, byte for byte; no model call paid twice; no temporary file left; every log still read whole.
 *
 * A reference run keeps a snapshot of the project before each step and counts that step's writes and calls; each stopped run
 * starts from the snapshot. By default a step is stopped at its first, middle and last write and at each of its first three
 * model calls; `SHERPA_KILL_ALL=1` stops it at every one in turn.
 */

const LONG = 3_600_000;
/**
 * The lift (S7-H, corpus C4): with `SHERPA_LIFT=<the repository's diff/ folder>`, each flow runs once, with no stop, and leaves
 * what the differential harness needs to run it again through the CLI on either engine: the answers its stand-ins served
 * (R0-03), its origin as an overlay on the sample, and a case that starts the flow and drives it to its end.
 */
const LIFT = process.env["SHERPA_LIFT"];
const SAMPLE = resolve(import.meta.dirname, "..", "examples", "notes");

/** How a lifted flow is started through the CLI, beside how the test starts it in process. */
interface Lift {
  name: string;
  overlay: string;
  entry: string[];
  files?: { to: string; text: string }[];
  then?: string[][];
  about: string;
}
/**
 * The whole harness takes an hour or more on the reference Mac, so `npm test` runs one flow, the quickest, as a check that the
 * harness and the stops still work; `SHERPA_RESUME=1` runs all six. The whole run is due before the TypeScript engine is tagged
 * as the oracle of the port (owner, 2026-12-15).
 */
const FULL = process.env["SHERPA_RESUME"] === "1";
const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const TOKENS = "Sources/NotesFeature/MotionTokens.swift";
const FEATURE = ".sherpa/ir/notes.feature.yaml";
const INTENT = "Once the user changes the title after a failed save, the notice of the failure goes away.";
const ALL = process.env["SHERPA_KILL_ALL"] === "1";
type S = Awaited<ReturnType<typeof frozenSample>> & { tools: FakeTools };

class Killed extends Error {}

/** What a run checked, for the S1 report: appended to the file `SHERPA_RESUME_REPORT` names (a passing run prints nothing). */
const tell = (line: string): void => {
  const path = process.env["SHERPA_RESUME_REPORT"];
  if (path) appendFileSync(path, `${line}\n`);
};

let script: Record<string, (call: ProviderCall) => ScriptedAnswer | undefined> = {};
const answering = (call: ProviderCall) => Object.entries(script).find(([prefix]) => call.label.startsWith(prefix))?.[1](call);

const CLEARS = {
  id: "titleChangeClearsNotice",
  title: "Changing the title after a failed save clears the notice",
  description: INTENT,
  origin: "D-006",
  covers: ["editNote", "StorageFailed"],
  start: { entry: "main", screen: "", with: [] },
  ports: [
    { operation: "store.list", expect: [], returns: '[{"id": "n1", "title": "Milk", "body": "", "status": "saved"}]', fails: "" },
    { operation: "store.save", expect: [], returns: "", fails: "Unavailable" },
  ],
  steps: [
    { send: "noteTapped", with: [{ name: "note", value: "notes[0]" }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "saveTapped", with: [], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "titleChanged", with: [{ name: "value", value: '"Milk and eggs"' }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "", with: [], screen: "NoteEdit", state: "editing", where: ['failure == ""'], visible: [], hidden: ["saveNotice"] },
  ],
};
const PATCH = { file: FEATURE, op: "replace", at: "screens/NoteEdit/viewState/transitions/editTitle/assign", yaml: `{title: value, failure: '""'}` };

/** The stand-in for code and G3's skill questions, as the creation test answers them. */
const implementer = (call: { label: string }) => (call.label.startsWith("implement:") ? writtenFrom(call as never) : call.label.startsWith("g3.skill:") ? { label: call.label, output: { holds: true, quote: "", reason: "" } } : undefined);

let base: Awaited<ReturnType<typeof frozenSample>>;
/** The project the probe stand-in reads: the one the step runs on. */
let probeRoot = "";

beforeAll(async () => {
  base = await frozenSample((call) => answering(call));
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(base, "G3", `${ir}@${target}`);
}, LONG);

afterEach(() => setBeforeRename(undefined));

/** Where a flow starts, and the session a copy of it runs with. */
interface Origin {
  root: string;
  session: (root: string) => S;
}

const frozen = (): Origin => ({
  root: base.root,
  session: (root) => {
    const tools = fakeTools(root);
    return Object.assign({ ...base, root, exec: tools.exec, tools }) as S;
  },
});

function copyOf(from: string, origin: Origin): S {
  const root = mkdtempSync(join(tmpdir(), "sherpa-resume-"));
  cpSync(from, root, { recursive: true });
  return origin.session(root);
}

/** What the person says when the flow asks: the answers in order, and the intent. */
interface Person {
  answers?: string[];
  intent?: string;
}

/** Counts, and when armed stops, the writes and the model calls of what runs. */
class Faults {
  writes = 0;
  calls = 0;
  stopAt: { kind: "write" | "call"; n: number } | undefined;

  arm(): void {
    setBeforeRename((path) => {
      if (path.includes(`${join(".sherpa", "runs")}`)) return; // the run log is a record of the run, not of its work
      this.writes += 1;
      if (this.stopAt?.kind === "write" && this.writes === this.stopAt.n) throw new Killed(`stopped at write ${this.writes} (${path})`);
    });
  }

  provider(inner: Provider): Provider {
    return {
      id: inner.id,
      capabilities: inner.capabilities,
      call: async (call: ProviderCall) => {
        this.calls += 1;
        if (this.stopAt?.kind === "call" && this.calls === this.stopAt.n) throw new Killed(`stopped at call ${this.calls} (${call.label})`);
        return inner.call(call);
      },
    };
  }
}

/** One move of a person or of the engine; null when the flow is done. `said` counts the answers given so far. */
async function advance(s: S, id: string, faults?: Faults, person: Person = {}, said = { n: 0 }): Promise<string | null> {
  const session = { ...s, exec: s.tools.exec, ...(faults ? { provider: faults.provider(s.provider) } : {}) } as S;
  probeRoot = s.root;
  const st = flowStatus(s.root, id, NOW());
  if (st.phase === "done") return null;
  if (st.waiting?.what === "confirm") {
    await flowConfirm(session, id, st.waiting.packet!, { key: OWNER });
    return `confirm ${st.waiting.confirm}`;
  }
  if (st.waiting?.what === "green-light") {
    await flowGreenLight(session, id, st.waiting.packet!, { key: OWNER });
    return "green-light";
  }
  // What the evaluator could not confirm (S2-06): the person says it is intended, one question at a time.
  if (st.waiting?.what === "answer" && st.waiting.act === "flow.answer" && st.waiting.questions?.[0]?.by === "evaluator") {
    const q = st.waiting.questions[0]!;
    flowAnswer(s.root, id, "yes: the harness means it", q.id, NOW());
    return `answer ${q.id}`;
  }
  // A question of the brief (S2-04): the person takes its default.
  if (st.waiting?.act === "question.close") {
    const q = st.waiting.questions![0]!;
    api.questionClose(s.root, st.waiting.subject!, q.id, { key: OWNER }, NOW());
    return `close ${q.id}`;
  }
  // A judge's question (S2-02): the person keeps the IR, with what answers it.
  if (st.waiting?.act === "finding.decide") {
    const q = st.waiting.questions![0]!;
    api.findingDecide(s.root, q.gate!, q.artifact!, q.id, "dismiss", "answered by the harness: the IR says what it means", OWNER, NOW());
    return `decide ${q.id}`;
  }
  if (st.waiting?.what === "answer" && st.waiting.act === "flow.answer" && person.answers) {
    const answer = person.answers[said.n];
    if (answer === undefined) throw new Error(`${id} asks more than the ${person.answers.length} answers given`);
    flowAnswer(s.root, id, answer, undefined, NOW());
    said.n += 1;
    return "answer";
  }
  if (st.waiting?.what === "intent" && person.intent) {
    api.changeIntent(s.root, id, person.intent, { key: OWNER }, NOW());
    return "intent";
  }
  if (st.waiting && st.waiting.what !== "unblock") throw new Error(`${id} waits for ${st.waiting.what}: ${st.waiting.why ?? ""}`);
  const ran = await flowNext(session, id);
  if (!ran.ran) throw new Error(`${id} ran nothing at ${st.step}: ${JSON.stringify(ran.status.waiting)}`);
  return ran.ran;
}

/** The files a flow leaves: the project's, without its run log, caches and lock, and with durations and write times left out. */
/** A code flow on iOS as the CLI starts it: the edited file, and its diff given with --diff-file. */
function codeLift(name: string, file: string, edit: (before: string) => string, about: string, then?: string[][]): Lift {
  const before = readFileSync(join(base.root, GEN, file), "utf8");
  const after = edit(before);
  return {
    name,
    overlay: "frozen",
    entry: ["flow", "code", "ios", "--diff-file", "{tmp}/edit.diff"],
    files: [
      { to: `${GEN}/${file}`, text: after },
      { to: "{tmp}/edit.diff", text: unifiedDiff(file, before, after) },
    ],
    ...(then ? { then } : {}),
    about,
  };
}

/** Runs a flow once to its end and writes its lifted case (S7-H, C4). Gives the steps it took. */
async function lifted(start: (s: S) => string, origin: Origin, person: Person, lift: Lift): Promise<string[]> {
  const dir = join(LIFT!, "cases", "c4", lift.name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  overlay(origin.root, join(LIFT!, "projects", lift.overlay));
  const reference = copyOf(origin.root, origin);
  const taken: string[] = [];
  process.env["SHERPA_RECORD_SERVED"] = dir;
  try {
    const id = start(reference);
    const said = { n: 0 };
    for (let i = 0; i < 200; i++) {
      const step = await advance(reference, id, undefined, person, said);
      setBeforeRename(undefined);
      if (step === null) break;
      taken.push(step);
    }
  } finally {
    delete process.env["SHERPA_RECORD_SERVED"];
  }
  for (const name of ["recording.yaml", "tools.yaml"]) if (!existsSync(join(dir, name))) writeFileSync(join(dir, name), "answers: []\n");
  // A program run in a temporary folder beside the project (the Result's copy, a build's scratch folder) is named by that
  // folder's path, which the replaying engine chooses anew: such an answer matches by pattern, any folder of the same kind.
  const tools = parseYaml(readFileSync(join(dir, "tools.yaml"), "utf8")) as { answers: Record<string, unknown>[] };
  const scratch = /\/[^\s]*\/sherpa-([a-z]+)-[A-Za-z0-9]{6}/g;
  const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  for (const answer of tools.answers) {
    const args = (answer["args"] as string[] | undefined) ?? [];
    const joined = args.join(" ");
    const cwd = String(answer["cwd"] ?? "");
    if (!scratch.test(joined) && !cwd.startsWith("../")) continue;
    scratch.lastIndex = 0;
    let pattern = "";
    let at = 0;
    for (const m of joined.matchAll(scratch)) {
      pattern += `${escape(joined.slice(at, m.index))}\\S*/sherpa-${m[1]}-[A-Za-z0-9]+`;
      at = m.index! + m[0].length;
    }
    pattern += escape(joined.slice(at));
    delete answer["args"];
    delete answer["cwd"];
    answer["argsMatch"] = `^${pattern}$`;
  }
  // The answers are mostly the stand-in builds' logs: kept compressed; the harness unpacks them into the sandbox.
  writeFileSync(join(dir, "tools.yaml.gz"), gzipSync(stringifyYaml(tools, { lineWidth: 0 }), { level: 9 }));
  rmSync(join(dir, "tools.yaml"));
  const here = `{repo}/diff/cases/c4/${lift.name}`;
  const kase = {
    id: `c4/${lift.name}`,
    about: `${lift.about} Lifted from test/resume.test.ts; it took: ${taken.join(", ")}.`,
    setup: "sample",
    overlay: `diff/projects/${lift.overlay}.tar.gz`,
    env: { SHERPA_RECORDING: `${here}/recording.yaml`, SHERPA_TOOLS: "{logs}/tools.yaml", SHERPA_NOW: NOW().toISOString(), SHERPA_SEED: "1" },
    unpack: [{ from: `diff/cases/c4/${lift.name}/tools.yaml.gz`, to: "{logs}/tools.yaml" }],
    // The stand-in machine of the tests (a simulator, a Gradle and an SDK that only the stand-in tools read).
    files: [{ to: "{home}/machine.yaml", text: readFileSync(join(process.env["SHERPA_HOME"]!, "machine.yaml"), "utf8") }, ...(lift.files ?? [])],
    steps: [
      { cli: [...lift.entry, "--json"], capture: { id: "/id" } },
      ...(lift.then ?? []).map((cli) => ({ cli: [...cli, "--json"] })),
      { drive: { flow: "{id}", answers: person.answers ?? [], ...(person.intent ? { intent: person.intent } : {}) } },
    ],
  };
  writeFileSync(join(dir, "case.yaml"), `# Corpus C4 (S7-H): written by SHERPA_LIFT on test/resume.test.ts; do not edit by hand.\n${JSON.stringify(kase, null, 1)}\n`);
  return taken;
}

/** The files a flow's origin has beside the sample's, and the sample's it has not: the case's overlay (written once per name). */
function overlay(root: string, to: string): void {
  if (existsSync(`${to}.tar.gz`)) return;
  // The origin's cache of model calls is part of it: a call answered from it never reached the recorded provider.
  const mine = files(root, true);
  const sample = files(SAMPLE);
  for (const [path, text] of Object.entries(mine)) {
    if (sample[path] === text) continue;
    mkdirSync(dirname(join(to, path)), { recursive: true });
    cpSync(join(root, path), join(to, path));
  }
  // The lifted flow does not sign: the tests' keys live only in their run, and no key goes in the repository. Signing changes
  // no model call and no program run; signed flows are cases of their own (N11).
  const config = join(to, ".sherpa", "config.yaml");
  const own = readFileSync(join(root, ".sherpa", "config.yaml"), "utf8");
  if (/^signing: ssh$/m.test(own)) {
    mkdirSync(dirname(config), { recursive: true });
    writeFileSync(config, own.replace(/^signing: ssh\n/m, ""));
  }
  const removed = Object.keys(sample).filter((path) => !(path in mine)).sort();
  mkdirSync(to, { recursive: true });
  writeFileSync(join(to, "removed.txt"), removed.map((p) => `${p}\n`).join(""));
  // Kept packed: the harness unpacks it over the sample.
  execFileSync("tar", ["-czf", `${to}.tar.gz`, "-C", to, "."]);
  rmSync(to, { recursive: true, force: true });
}

function files(root: string, cache = false): Record<string, string> {
  const out: Record<string, string> = {};
  const skip = cache ? /^\.sherpa\/(runs|cache\/build)(\/|$)|^\.sherpa\/\.lock$|(^|\/)(build|DerivedData|\.build|\.gradle)(\/|$)/ : /^\.sherpa\/(runs|cache)(\/|$)|^\.sherpa\/\.lock$|^\.sherpa\/changes\/[^/]+\/apply(\/|$)|(^|\/)(build|DerivedData|\.build|\.gradle)(\/|$)/;
  const walk = (rel: string) => {
    for (const entry of readdirSync(join(root, rel), { withFileTypes: true })) {
      const path = rel ? `${rel}/${entry.name}` : entry.name;
      if (skip.test(path) || entry.name === ".git") continue;
      if (entry.isDirectory()) walk(path);
      else {
        // Durations are measured, and an IR operation is stamped with the time it was written: never the same twice, so not
        // part of the end compared.
        let text = readFileSync(join(root, path), "utf8").replace(/("?(?:machineMs|durationMs)"?:\s*)\d+(\.\d+)?/g, "$1<measured>");
        if (path.startsWith(".sherpa/ir/operations/")) text = text.replace(/"at":"[^"]*"/g, '"at":"<written>"');
        out[path] = text;
      }
    }
  };
  walk("");
  return out;
}

/** The model calls a run paid for (not answered from the cache), by label. */
function paid(root: string): string[] {
  const dir = join(root, ".sherpa/runs");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith(".jsonl"))
    .flatMap((f) => jsonLines(readFileSync(join(dir, f), "utf8")))
    .filter((e) => e["event"] === "call" && !e["cached"])
    .map((e) => String(e["label"]))
    .sort();
}

const temporaries = (state: Record<string, string>): string[] => Object.keys(state).filter((p) => p.endsWith(".sherpa-tmp"));

/** The points a step is stopped at: its writes and calls, all of them or a sample. */
function pointsOf(writes: number, calls: number): { kind: "write" | "call"; n: number }[] {
  const w = ALL ? Array.from({ length: writes }, (_, i) => i + 1) : [...new Set([1, Math.ceil(writes / 2), writes])].filter((n) => n >= 1);
  const c = Array.from({ length: ALL ? calls : Math.min(calls, 3) }, (_, i) => i + 1);
  return [...c.map((n) => ({ kind: "call" as const, n })), ...w.map((n) => ({ kind: "write" as const, n }))];
}

/**
 * Runs the flow `start` makes to its end once, then again stopped at each point of each step, and compares every end with the
 * first. Gives what was checked, for the test's report.
 */
async function everyStepResumes(start: (s: S) => string, origin: Origin = frozen(), person: Person = {}, lift?: Lift): Promise<string[]> {
  if (LIFT) return lift ? lifted(start, origin, person, lift) : [];
  const reference = copyOf(origin.root, origin);
  const id = start(reference);
  const snapshots: { step: string; root: string; writes: number; calls: number; said: number }[] = [];
  const said = { n: 0 };
  for (let i = 0; i < 80; i++) {
    const snapshot = mkdtempSync(join(tmpdir(), "sherpa-resume-at-"));
    cpSync(reference.root, snapshot, { recursive: true });
    const before = said.n;
    const faults = new Faults();
    faults.arm();
    const step = await advance(reference, id, faults, person, said);
    setBeforeRename(undefined);
    if (step === null) {
      rmSync(snapshot, { recursive: true, force: true });
      break;
    }
    snapshots.push({ step, root: snapshot, writes: faults.writes, calls: faults.calls, said: before });
  }
  const expected = files(reference.root);
  const expectedPaid = paid(reference.root);
  const checked: string[] = [];
  for (const at of snapshots) {
    for (const point of pointsOf(at.writes, at.calls)) {
      const s = copyOf(at.root, origin);
      const told = { n: at.said };
      const faults = new Faults();
      faults.stopAt = point;
      faults.arm();
      const stopped = await advance(s, id, faults, person, told).then(
        () => undefined,
        (e: Error) => e,
      );
      setBeforeRename(undefined);
      const where = `${at.step}, ${point.kind} ${point.n} of ${point.kind === "write" ? at.writes : at.calls}`;
      expect(stopped, `${where}: the stop was reached`).toBeInstanceOf(Error);
      // The flow goes on from where it stopped, as a person would make it: flow.next, or the act again.
      try {
        // An act stopped part way is given again: the answers start where the stopped run started.
        told.n = at.said;
        for (let i = 0; i < 80 && (await advance(s, id, undefined, person, told)) !== null; i++);
      } catch (error) {
        throw new Error(`${where}: the flow did not go on: ${error instanceof Error ? error.message : String(error)}`);
      }
      const state = files(s.root);
      expect(temporaries(state), `${where}: no temporary file is left`).toEqual([]);
      expect(state, `${where}: the end is the end of a run nobody stopped`).toEqual(expected);
      expect(paid(s.root), `${where}: no model call is paid twice`).toEqual(expectedPaid);
      checked.push(where);
      rmSync(s.root, { recursive: true, force: true });
    }
    rmSync(at.root, { recursive: true, force: true });
  }
  return checked;
}

describe("everything resumes (S1-00, P-B): a step stopped at a model call or a write goes on to the same end", () => {
  it("a neutral code flow: the checks on the code, the Result packet, the Result (applied in a copy), G4", async () => {
    script = {};
    const checked = await everyStepResumes((s) => {
      const path = join(s.root, GEN, MODEL);
      const before = readFileSync(path, "utf8");
      writeFileSync(path, `${before}\n// tidier\n`);
      const change = flowStart(s.root, { mode: "code", target: "ios", diff: unifiedDiff(MODEL, before, `${before}\n// tidier\n`) }, NOW());
      api.changeIntent(s.root, change.id, "A tidier editor; nothing a user sees changes.", { neutral: true, key: OWNER }, NOW());
      return change.id;
    }, frozen(), {}, codeLift("neutral", MODEL, (before) => `${before}\n// tidier\n`, "A neutral edit of the iOS code to done.", [["flow", "intent", "{id}", "A tidier editor; nothing a user sees changes.", "--neutral"]]));
    tell(`[S1-00] neutral code flow, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, LONG);

  it.runIf(FULL || !!LIFT)("a token flow: the Result packet, the Result writing both targets again, G4", async () => {
    script = {};
    const checked = await everyStepResumes((s) => {
      const path = join(s.root, GEN, TOKENS);
      const before = readFileSync(path, "utf8");
      const after = before.replace("duration: 0.3)", "duration: 0.25)");
      writeFileSync(path, after);
      return flowStart(s.root, { mode: "code", target: "ios", diff: unifiedDiff(TOKENS, before, after) }, NOW()).id;
    }, frozen(), {}, codeLift("token", TOKENS, (before) => before.replace("duration: 0.3)", "duration: 0.25)"), "A motion token changed in the iOS code, to done."));
    tell(`[S1-00] token flow, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, LONG);

  it.runIf(FULL || !!LIFT)("a refactor flow: the engine's rename in a copy and its swap, Verify, the Result packet, the Result, G4", async () => {
    script = {};
    const checked = await everyStepResumes((s) => flowStart(s.root, { mode: "spec", ir: "notes.feature", refactor: { kind: "rename", element: "NotEditable", to: "ReadOnly" } }, NOW()).id, frozen(), {}, {
      name: "refactor",
      overlay: "frozen",
      entry: ["flow", "spec", "--ir", "notes.feature", "--rename", "NotEditable=ReadOnly"],
      about: "A rename as a spec flow, to done.",
    });
    tell(`[S1-00] refactor flow, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, LONG);

  it.runIf(FULL || !!LIFT)("a backport: the diff reader, the person's answers and intent, scenarios, Behavior, the reviser, the checks on the code, the Result", async () => {
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      "g2.probe:": (call) => {
        const ws = Workspace.load(probeRoot);
        const file = ws.file(call.label.split(":")[1]!)!;
        const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
        return { label: call.label, output: { guesses: [], predictions } };
      },
    };
    const checked = await everyStepResumes(
      (s) => {
        const path = join(s.root, GEN, MODEL);
        const before = readFileSync(path, "utf8");
        const after = before.replace('let _ = "editTitle"\n', 'let _ = "editTitle"\nfailure = ""\n');
        writeFileSync(path, after);
        return flowStart(s.root, { mode: "code", target: "ios", diff: unifiedDiff(MODEL, before, after) }, NOW()).id;
      },
      frozen(),
      { answers: ["Yes, keep it", "Yes, keep it", "Yes, keep it"], intent: INTENT },
      codeLift("backport", MODEL, (before) => before.replace('let _ = "editTitle"\n', 'let _ = "editTitle"\nfailure = ""\n'), "A backport of an iOS edit into the IR, to done."),
    );
    tell(`[S1-00] backport, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, LONG);

  it.runIf(FULL || !!LIFT)("a creation from an interview: the interviewer, G1, the IR writer, Verify, the Result on both targets, G4", async () => {
    script = {};
    const root = sampleCopy({ ir: false, real: true });
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));
    const origin: Origin = {
      root,
      session: (at) => {
        const tools = fakeTools(at);
        return { root: at, provider: standIn(at, implementer), now: NOW, exec: tools.exec, tools } as unknown as S;
      },
    };
    const checked = await everyStepResumes((s) => flowStart(s.root, { mode: "create", brief: "notes", request: fixture.request! }, NOW()).id, origin, { answers: fixture.answers! }, {
      name: "creation",
      overlay: "no-ir",
      entry: ["flow", "create", "notes", "--request", fixture.request!],
      about: "A new app from an interview, to done.",
    });
    tell(`[S1-00] creation, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, 3 * LONG); // 91 stops, each replaying the green light twice on both targets (S2-06): over an hour on the reference Mac

  it.runIf(FULL || !!LIFT)("a spec flow: the scenario writer, Behavior, the reviser, Verify, the Result packet, the Result, G4", async () => {
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      "g2.probe:": (call) => {
        const ws = Workspace.load(probeRoot);
        const file = ws.file(call.label.split(":")[1]!)!;
        const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
        return { label: call.label, output: { guesses: [], predictions } };
      },
    };
    const checked = await everyStepResumes((s) => {
      return flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT, key: OWNER }, NOW()).id;
    }, frozen(), {}, { name: "spec", overlay: "frozen", entry: ["flow", "spec", INTENT, "--ir", "notes.feature"], about: "A spec flow from an intent, to done." });
    tell(`[S1-00] spec flow, ${checked.length} stops: ${checked.join("; ")}`);
    expect(checked.length).toBeGreaterThan(0);
  }, LONG);
});

