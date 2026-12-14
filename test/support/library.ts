import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import * as api from "../../src/core/api.js";
import type { ProviderCall } from "../../src/core/model/types.js";
import { FROZEN, fakeTools, writtenFrom, type FakeTools } from "./code-side.js";
import { BRIEF, QUESTIONS } from "./notes.js";
import { approveAs } from "./signers.js";
import { dataOf, freeze, NOW, sampleCopy, standIn, REPO, type Override } from "./stand-in.js";

/** The fixture of library delivery (M17): the sample's interview with one more answer, and native modules for a library. */
export const FIXTURE = join(REPO, "test", "fixtures", "library");

/** The interviewer's ninth question, on delivery, with the two options the prompt names. */
export const DELIVERY_QUESTION = "How is each platform's code delivered: as an app to publish, or as a library for an app you already have? The default is an app to publish.";

/** The brief of the library fixture: the sample's, with each target delivered as a library, citing the ninth answer. */
export const LIBRARY_BRIEF = {
  ...BRIEF,
  delivery: [
    { target: "ios", form: "library", turns: [19] },
    { target: "android", form: "library", turns: [19] },
  ],
};

/** The stand-in for the library fixture: it asks the ninth question and writes the brief with its delivery section. */
export function libraryAnswers(brief: object = LIBRARY_BRIEF): Override {
  return (call: ProviderCall) => {
    if (call.label.split(":")[0] === "interview.turn") {
      const asked = (dataOf(call)[0]?.text.match(/\] interviewer:/g) ?? []).length;
      if (asked === QUESTIONS.length) return { label: call.label, output: { done: false, question: DELIVERY_QUESTION } };
      if (asked > QUESTIONS.length) return { label: call.label, output: { done: true, question: "" } };
      return undefined;
    }
    if (call.label.split(":")[0] === "interview.brief") return { label: call.label, output: brief };
    return undefined;
  };
}

/** A copy of the sample turned into the library fixture: its interview and its native modules. */
export function libraryCopy(options: { real?: boolean } = {}): string {
  const root = sampleCopy(options);
  cpSync(join(FIXTURE, "interview.yaml"), join(root, "fixtures", "interview.yaml"));
  cpSync(join(FIXTURE, "native"), join(root, "native"), { recursive: true });
  return root;
}

/** The library fixture with the brief written and approved at G1. */
export async function libraryBriefed(override?: Override, options: { real?: boolean; brief?: object } = {}) {
  const root = libraryCopy({ real: options.real ?? true });
  const answers = libraryAnswers(options.brief);
  const provider = standIn(root, (call) => override?.(call) ?? answers(call));
  const session = { root, provider, runId: "test", now: NOW };
  const interview = await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
  await approveAs(session, "G1", "notes");
  return Object.assign(session, { interview });
}

/** The library fixture with the real packs, frozen up to its composition, with stand-ins for the models and the build tools. */
export async function frozenLibrary(override?: Override, before?: (root: string) => void) {
  const implementer: Override = (call) => override?.(call) ?? (call.label.startsWith("implement:") ? writtenFrom(call) : call.label.startsWith("g3.skill:") ? { label: call.label, output: { holds: true, quote: "", reason: "" } } : undefined);
  const session = await libraryBriefed(implementer, { real: true });
  // As frozenSample does: iOS runs its view tests hosted in an app (0109), and a library delivers none, so Android's only.
  const config = join(session.root, ".sherpa", "config.yaml");
  writeFileSync(config, readFileSync(config, "utf8").replace(/^viewTests: .*$/m, "viewTests: [android]"));
  before?.(session.root);
  await freeze(session, ...FROZEN, "notes.app");
  const tools = fakeTools(session.root);
  return Object.assign(session, { exec: tools.exec, tools }) as typeof session & { exec: FakeTools["exec"]; tools: FakeTools };
}
