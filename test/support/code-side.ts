import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Exec } from "../../src/core/generate/adapter.js";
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
  const body = stub.replaceAll('fatalError("sherpa: not generated")', "made()").replaceAll('"sherpa: not generated"', "made()");
  return { label: call.label, output: { content: change(`${body}\n${trace.map((id) => `// sherpa:${id}\nlet _ = "${id}"\n`).join("")}`), gapElement: "", gap: "" } };
}

export interface FakeTools {
  exec: Exec;
  /** The commands run, by name. */
  ran: string[];
  build: { code: number; output: string };
  test?: { code: number; output: string };
  contract?: (lines: string[]) => string[];
}

/** Stands in for swift format and xcodebuild: every command passes unless the test says otherwise, and every scenario test is reported as passed. */
export function fakeTools(root: string): FakeTools {
  const tools: FakeTools = {
    ran: [],
    build: { code: 0, output: "" },
    exec: async (program, args) => {
      const name = program === "swift" ? args[1]! : args[0] === "build-for-testing" ? "build" : args[0] === "test" ? "contract" : "test";
      tools.ran.push(name);
      if (name === "build") return { ...tools.build, timedOut: false };
      if (name === "test") {
        if (tools.test) return { ...tools.test, timedOut: false };
        const module = args.find((a) => a.startsWith("-only-testing:"))!.slice("-only-testing:".length);
        const dir = join(root, "generated/ios/Tests", module);
        const names = ["ScenarioTests", "DomainTests"].flatMap((suite) => {
          const file = join(dir, `${suite}.swift`);
          return existsSync(file) ? [...readFileSync(file, "utf8").matchAll(/func (test_\w+)\(/g)].map((m) => `Test Case '-[${module}.${suite} ${m[1]}]' passed (0.001 seconds).`) : [];
        });
        return { code: 0, output: names.join("\n"), timedOut: false };
      }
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
  return tools;
}

/** The sample with the real iOS pack, briefed and frozen up to the feature, with stand-ins for the models and the build tools. */
export async function frozenSample(override?: Override) {
  const implementer: Override = (call) => override?.(call) ?? (call.label.startsWith("implement:") ? writtenFrom(call) : call.label.startsWith("g3.skill:") ? { label: call.label, output: { holds: true, quote: "", reason: "" } } : undefined);
  const session = await briefed(implementer, { real: true });
  await freeze(session, ...FROZEN);
  const tools = fakeTools(session.root);
  return Object.assign(session, { exec: tools.exec, tools }) as api.Session & { provider: typeof session.provider; tools: FakeTools };
}
