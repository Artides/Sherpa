import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Exec } from "../../src/core/generate/adapter.js";
import { recordServedTool, setToolsRoot } from "../../src/core/generate/scripted-tools.js";
import type { ScriptedAnswer } from "../../src/core/model/scripted.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import * as api from "../../src/core/api.js";
import { briefed, dataOf, freeze, type Override } from "./stand-in.js";

export const FROZEN = ["notes.domain", "notes.note-store", "notes.feature"];

/** What a careful implementer answers in tests: the stub with its placeholders replaced and every element marked. Never compiled. */
export function writtenFrom(call: ProviderCall, change: (content: string) => string = (c) => c): ScriptedAnswer {
  const text = call.messages.map((m) => (typeof m.content === "string" ? m.content : "")).join("\n");
  const stub = dataOf(call).find((d) => d.source === "stub")!.text;
  const trace = (/^Trace: (.*)$/m.exec(text)?.[1] ?? "nothing").split(", ").filter((id) => id !== "nothing");
  const body = stub.replaceAll('fatalError("sherpa: not generated")', "made()").replaceAll('TODO("sherpa: not generated")', "made()").replaceAll('"sherpa: not generated"', "made()");
  return { label: call.label, output: { content: change(`${body}\n${trace.map((id) => `// sherpa:${id}\nlet _ = "${id}"\n`).join("")}`), gapElement: "", gap: "" } };
}

export interface FakeTools {
  exec: Exec;
  /** The commands run, by name. */
  ran: string[];
  build: { code: number; output: string };
  test?: { code: number; output: string };
  contract?: (lines: string[]) => string[];
  /** When set, the contract test of the module people own does not start: this is what its command gives. */
  contractFails?: { code: number; output: string };
  /** Where each command ran. */
  cwds: string[];
  /** Changes what a target's tests say they observed at a step; gives nothing to drop the line. `hooks`: the run with the bodies of the neutral hooks (M14). */
  observed?: (target: "ios" | "android", line: any, hooks: boolean) => any;
  /** Changes the accessibility tree a view test says it read at a step (`SHERPA-VIEW`); gives nothing to drop the line (M14). */
  view?: (target: "ios" | "android", line: any, hooks: boolean) => any;
  /** What the app's debug build gives (M16, G3 of a composition); passes by default. */
  buildApp?: { code: number; output: string };
  /** What the hosted view tests of iOS give (0109), in place of a faithful run. */
  viewTests?: { code: number; output: string };
  /** What the unsigned release build gives (M16, G4 layer 5); passes by default. */
  release?: { code: number; output: string };
  /** Changes the facts the built product declares (`SHERPA-DECLARED`), which by default are exactly what the IR derives. */
  declared?: (target: "ios" | "android", facts: { kind: string; value: string }[]) => { kind: string; value: string }[];
  /** What a release check prints (`SHERPA-CHECK`), by check id; by default one passing line with a fingerprint. */
  checks?: Record<string, any[]>;
  /** What the package command prints; by default an artifact it writes under {work}/dist. */
  packaged?: { code: number; output: string };
  /** A library's commands (M17): what building it, staging it and building its consumer app give; they pass by default. */
  buildLibrary?: { code: number; output: string };
  stage?: { code: number; output: string };
  buildConsumer?: { code: number; output: string };
  /** Changes the SHERPA-CONTRACT lines the consumer's own implementation of the port it overrides gives (M17). */
  override?: (lines: string[]) => string[];
  /** The arguments and the environment of every command run, in order (M17: a secret is never in the arguments). */
  calls: { name: string; args: string[]; env?: Record<string, string> }[];
}

/** The names of the passed tests of a folder of generated tests, and what a faithful implementation prints while they run. */
function testRun(tools: FakeTools, target: "ios" | "android", dir: string, data: string, passed: (suite: string, test: string) => string, hooks = false): string {
  if (!existsSync(dir)) return "";
  const ext = target === "ios" ? ".swift" : ".kt";
  const lines: string[] = [];
  for (const name of readdirSync(dir).filter((n) => n.endsWith(`Tests${ext}`)).sort()) {
    const suite = name.slice(0, -ext.length);
    const source = readFileSync(join(dir, name), "utf8");
    lines.push(...[...source.matchAll(/(?:func|fun) (test_\w+)\(/g)].map((m) => passed(suite, m[1]!)));
    // A view test (M14): one SHERPA-VIEW line per step, with the tree the engine expects, as a faithful view gives it.
    if (source.includes("SHERPA-VIEW") && existsSync(join(data, "views.json"))) {
      const views = JSON.parse(readFileSync(join(data, "views.json"), "utf8"));
      for (const scenario of views.scenarios ?? []) {
        for (const step of scenario.steps) {
          const line = { suite: views.ir, scenario: scenario.id, step: step.step, tree: step.tree };
          const out = tools.view ? tools.view(target, line, hooks) : line;
          if (out) lines.push(`${target === "android" ? "    " : ""}SHERPA-VIEW ${JSON.stringify(out)}`);
        }
      }
      continue;
    }
    const said = /"suite"(?:: | to JsonPrimitive\()"([^"]+)"/.exec(source)?.[1];
    const vectors = /(vectors[\w-]*)(?:\.json|", withExtension)/.exec(source)?.[1];
    if (!said || !vectors || !existsSync(join(data, `${vectors}.json`))) continue;
    for (const scenario of JSON.parse(readFileSync(join(data, `${vectors}.json`), "utf8")).scenarios ?? []) {
      for (const record of scenario.records) {
        const { stack, screen, state, viewState, derived, visible } = record;
        const line = { suite: said, scenario: scenario.id, step: record.step, observed: { stack, screen, state, viewState, derived, visible, calls: record.calls.map((c: any) => ({ operation: c.operation, args: c.args })) } };
        const out = tools.observed ? tools.observed(target, line, hooks) : line;
        if (out) lines.push(`${target === "android" ? "    " : ""}SHERPA-OBSERVED ${JSON.stringify(out)}`);
      }
    }
  }
  return lines.join("\n");
}

/** Stands in for swift format and xcodebuild, and for Gradle with ktlint and JUnit: every command passes unless the test says otherwise, and every scenario test is reported as passed. */
/** The project a folder is in: the nearest folder above it with a configuration. */
function projectOf(cwd: string): string | undefined {
  for (let dir = cwd; dir !== dirname(dir); dir = dirname(dir)) if (existsSync(join(dir, ".sherpa", "config.yaml"))) return dir;
  return undefined;
}

export function fakeTools(given: string): FakeTools {
  const tools: FakeTools = {
    ran: [],
    cwds: [],
    calls: [],
    build: { code: 0, output: "" },
    exec: async (program, args, options) => {
      // The project the command runs in: the one given, or a copy of it when the command runs there.
      const root = /^(.*)\/generated\/(?:ios|android)(?:\/|$)/.exec(options.cwd)?.[1] ?? projectOf(options.cwd) ?? given;
      // Gradle, as the Android pack runs it: env ANDROID_HOME=… gradle -p <dir> … <task> [-P…].
      // xcodebuild under env (the iOS pack's tests with the hooks' bodies) is no Gradle.
      const task = program === "/usr/bin/env" && !args.includes("xcodebuild") ? args.find((a) => /^(:[\w-]+:sherpa(Build|Test)|ktlintFiles|test|assembleDebug|bundleRelease)$/.test(a)) : undefined;
      const gradle = task === undefined ? undefined : task.endsWith("sherpaBuild") ? "build" : task.endsWith("sherpaTest") ? "test" : task === "test" ? "contract" : task === "assembleDebug" ? "buildApp" : task === "bundleRelease" ? "release" : args.includes("-Pformat=true") ? "format" : "lint";
      // The pack's scripts (M16): node <pack>/scripts/<name>.mjs …
      const script = program === process.execPath ? /scripts\/([\w-]+)\.mjs$/.exec(args[0] ?? "")?.[1] : undefined;
      // A library's steps (M17): node <pack>/scripts/library.mjs <step> …
      const step = script === "library" ? ({ build: "buildLibrary", stage: "stage", consumer: "buildConsumer", declared: "declared", override: "override", package: "packageLibrary" } as Record<string, string>)[args[1] ?? ""] : undefined;
      const name =
        step ??
        gradle ??
        (script === "declared" ? "declared" : script === "package" ? "package" : script?.startsWith("check-") ? `check` : script === "launch" ? "launch" : undefined) ??
        (program === "swift" ? args[1]! : args[0] === "build-for-testing" ? "build" : args[0] === "test" ? "contract" : args[0] === "build" && args.includes("-project") ? "buildApp" : args[0] === "archive" ? "release" : "test");
      // The tests with the bodies of the neutral hooks in place (M14): the pack's testHooks command.
      const hooks = args.some((a) => /SHERPA_HOOKS=on|sherpa\.hooks=on/.test(a));
      // The hosted view tests of iOS (0109): xcodebuild test on the app project, in its test host.
      const xcode = program === "xcodebuild" ? args : program === "/usr/bin/env" && args.includes("xcodebuild") ? args.slice(args.indexOf("xcodebuild") + 1) : undefined;
      if (xcode && xcode[0] === "test" && xcode.includes("-project")) {
        tools.ran.push(hooks ? "viewTestsHooks" : "viewTests");
        tools.cwds.push(options.cwd);
        if (tools.viewTests) return { ...tools.viewTests, timedOut: false };
        const bundle = args.find((a) => a.startsWith("-only-testing:"))!.slice("-only-testing:".length);
        const dir = join(root, "generated/ios/App/TestHost", bundle);
        return { code: 0, output: testRun(tools, "ios", dir, dir, (suite, test) => `Test Case '-[${bundle}.${suite} ${test}]' passed (0.001 seconds).`, hooks), timedOut: false };
      }
      tools.ran.push(name === "test" && hooks ? "testHooks" : name);
      tools.cwds.push(options.cwd);
      tools.calls.push({ name, args: [...args], ...(options.env ? { env: { ...options.env } } : {}) });
      if (name === "buildLibrary") return { ...(tools.buildLibrary ?? { code: 0, output: "" }), timedOut: false };
      if (name === "stage") return { ...(tools.stage ?? { code: 0, output: "" }), timedOut: false };
      if (name === "buildConsumer") return { ...(tools.buildConsumer ?? { code: 0, output: "" }), timedOut: false };
      if (name === "packageLibrary") {
        if (tools.packaged) return { ...tools.packaged, timedOut: false };
        const dist = join(args[4]!, "dist");
        mkdirSync(dist, { recursive: true });
        const file = join(dist, "library.zip");
        writeFileSync(file, `a library package made at ${options.cwd}`);
        return { code: 0, output: `SHERPA-ARTIFACT ${JSON.stringify({ path: file })}`, timedOut: false };
      }
      if (name === "override") {
        // The consumer's own implementation hands each call to the module the library ships, which does what the port says.
        const vectors = JSON.parse(readFileSync(join(root, ".sherpa/tests/notes.note-store/0.1.0/vectors.json"), "utf8"));
        const lines = vectors.cases.flatMap((c: any) => c.calls.map((call: any, index: number) => JSON.stringify({ case: c.id, call: index, operation: call.operation, args: call.args, result: call.operation === "save" ? { ...call.args.note, id: call.args.note.id || "new-1" } : [] })));
        return { code: 0, output: (tools.override?.(lines) ?? lines).map((l: string) => `SHERPA-CONTRACT ${l}`).join("\n"), timedOut: false };
      }
      if (name === "build") return { ...tools.build, timedOut: false };
      if (name === "buildApp") return { ...(tools.buildApp ?? { code: 0, output: "" }), timedOut: false };
      if (name === "release") return { ...(tools.release ?? { code: 0, output: "" }), timedOut: false };
      if (name === "launch") return { code: 0, output: "", timedOut: false };
      if (name === "declared") {
        // The product declares what the IR derives: the engine's own facts, which a test may change.
        const target = /generated\/(ios|android)/.exec(options.cwd)?.[1] as "ios" | "android";
        const facts = api.appFactsOf(root, "notes.app", target);
        const derived = Object.entries(facts.declares).flatMap(([kind, values]) => values.map((value) => ({ kind, value })));
        const all = [{ kind: "name", value: facts.name }, ...derived, ...(target === "ios" ? [{ kind: "privacy", value: "manifest" }, ...facts.data.filter((d) => d.leaves && d.category).map((d) => ({ kind: "privacy", value: d.category! }))] : [])];
        const out = tools.declared ? tools.declared(target, all) : all;
        return { code: 0, output: out.map((f) => `SHERPA-DECLARED ${JSON.stringify(f)}`).join("\n"), timedOut: false };
      }
      if (name === "check") {
        const id = /check-([\w-]+)\.mjs$/.exec(args[0]!)![1]!;
        const lines = tools.checks?.[id] ?? [{ ok: true, fingerprint: `sha256:${"a".repeat(64)}`, expires: "2027-12-31" }];
        return { code: 0, output: lines.map((l) => `SHERPA-CHECK ${JSON.stringify(l)}`).join("\n"), timedOut: false };
      }
      if (name === "package") {
        if (tools.packaged) return { ...tools.packaged, timedOut: false };
        const work = args[2]!;
        const dist = join(work, "dist");
        mkdirSync(dist, { recursive: true });
        const file = join(dist, /ios/.test(args[0]!) ? "app.ipa" : "app-release.aab");
        writeFileSync(file, `a signed package made at ${options.cwd}`);
        return { code: 0, output: `SHERPA-ARTIFACT ${JSON.stringify({ path: file })}`, timedOut: false };
      }
      if (name === "test" && gradle) {
        if (tools.test) return { ...tools.test, timedOut: false };
        const slug = task!.split(":")[1]!;
        const dir = join(root, "generated/android", slug, "src/test/kotlin/generated", ...slug.split("-").reduce<string[]>((parts, word, i) => (i < 2 ? [...parts, word] : [...parts.slice(0, -1), parts.at(-1)! + word]), []));
        return { code: 0, output: testRun(tools, "android", dir, join(root, "generated/android", slug, "src/test/resources"), (suite, test) => `${suite} > ${test} PASSED\n`, hooks), timedOut: false };
      }
      if (name === "test") {
        if (tools.test) return { ...tools.test, timedOut: false };
        const module = args.find((a) => a.startsWith("-only-testing:"))!.slice("-only-testing:".length);
        const dir = join(root, "generated/ios/Tests", module);
        return { code: 0, output: testRun(tools, "ios", dir, dir, (suite, test) => `Test Case '-[${module}.${suite} ${test}]' passed (0.001 seconds).`, hooks), timedOut: false };
      }
      if (name === "contract" && tools.contractFails) return { ...tools.contractFails, timedOut: false };
      if (name === "contract") {
        // An implementation that does what the port says: save gives the note back with an id, list gives a list.
        const vectors = JSON.parse(readFileSync(join(root, ".sherpa/tests/notes.note-store/0.1.0/vectors.json"), "utf8"));
        const lines = vectors.cases.flatMap((c: any) =>
          c.calls.map((call: any, index: number) =>
            JSON.stringify({ case: c.id, call: index, operation: call.operation, args: call.args, result: call.operation === "save" ? { ...call.args.note, id: call.args.note.id || "new-1" } : [] }),
          ),
        );
        return { code: 0, output: (tools.contract?.(lines) ?? lines).map((l: string) => `SHERPA-CONTRACT ${l}`).join("\n"), timedOut: false };
      }
      return { code: 0, output: "", timedOut: false };
    },
  };
  // What the stand-ins serve can be exported as a tools file (S7-R0-03), for a spawned engine to replay.
  const inner = tools.exec;
  tools.exec = async (program, args, options) => {
    const result = await inner(program, args, options);
    if (process.env["SHERPA_RECORD_SERVED"]) {
      setToolsRoot(given);
      recordServedTool({ program, args, cwd: options.cwd, timeoutMs: options.timeoutMs, ...(options.env ? { env: options.env } : {}) }, result);
    }
    return result;
  };
  return tools;
}

/** The sample with the real packs, briefed and frozen up to the feature, with stand-ins for the models and the build tools. */
export async function frozenSample(override?: Override, before?: (root: string) => void) {
  const implementer: Override = (call) => override?.(call) ?? (call.label.startsWith("implement:") ? writtenFrom(call) : call.label.startsWith("g3.skill:") ? { label: call.label, output: { holds: true, quote: "", reason: "" } } : undefined);
  const session = await briefed(implementer, { real: true });
  // The sample has view tests on both targets; on iOS they run hosted in the app (0109), which is not frozen here. The
  // code side's tests run with Android's view tests only, as before; a test of iOS's turns them on and freezes the app.
  const config = join(session.root, ".sherpa", "config.yaml");
  writeFileSync(config, readFileSync(config, "utf8").replace(/^viewTests: .*$/m, "viewTests: [android]"));
  before?.(session.root);
  await freeze(session, ...FROZEN);
  const tools = fakeTools(session.root);
  return Object.assign(session, { exec: tools.exec, tools }) as api.Session & { provider: typeof session.provider; tools: FakeTools };
}
