import { cpSync, mkdtempSync, readdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as api from "../../src/core/api.js";
import { recordDraft, REPO, standIn, NOW, type Override } from "./stand-in.js";
import { OWNER, PEOPLE, PORT_OWNER, proposal } from "./signers.js";

export const STEPS = join(REPO, "examples", "steps");
const FIXTURE = join(REPO, "test", "fixtures", "steps");

/**
 * A copy of the step-counter pilot with the domain and the port of its IR as a writer could have written them. The files are
 * a hand-written stand-in's answer (test/fixtures/steps), never the sample's IR: the sample stops at its brief, and its IR is
 * the IR writer's. The stub packs stand in for the real ones; the approvers file of the test people is signed and trusted.
 */
export function pilotCopy(): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-steps-"));
  cpSync(STEPS, root, { recursive: true, filter: (from) => !/\/(app|\.sherpa\/cache|\.sherpa\/runs)$/.test(from) });
  cpSync(join(REPO, "test", "fixtures", "packs"), join(root, ".sherpa", "packs"), { recursive: true });
  for (const name of readdirSync(FIXTURE).filter((n) => n.endsWith(".yaml"))) {
    cpSync(join(FIXTURE, name), join(root, ".sherpa", "ir", name));
    recordDraft(root, join(".sherpa", "ir", name), null, "irWriter");
  }
  // The owner of the project, and the person who writes the StepSensor modules, who alone signs the port's G2 (0080).
  api.approversSign(root, proposal([PEOPLE[0]!, { id: "steps-port-owner", name: "Steps Port Owner", key: readFileSync(`${PORT_OWNER}.pub`, "utf8").trim(), roles: ["port-owner:steps.step-sensor"] }]), OWNER);
  api.approversTrust(root);
  return root;
}

export function pilotSession(override?: Override): api.Session & { provider: ReturnType<typeof standIn> } {
  const root = pilotCopy();
  return { root, provider: standIn(root, override), runId: "test", now: NOW };
}

/** The interviewer's side of the pilot, with options where a choice is natural: what a model would return, written by hand. */
export const STEPS_QUESTIONS: { question: string; options?: string[]; default?: string }[] = [
  { question: "What does a user see and do, from opening the app, and where does the app start?" },
  { question: "What is the daily goal, and when is it reached?", options: ["A fixed goal of 8,000 steps a day", "A goal each user sets", "No goal in this version"], default: "A fixed goal of 8,000 steps a day" },
  { question: "Where do the steps come from, and who owns the code that reads them?" },
  { question: "What does a day show when the phone cannot answer for it?", options: ["No data", "Zero steps"], default: "No data" },
  { question: "What happens when access to motion data is denied, restricted, or not asked yet?" },
  { question: "What does the user see when something else fails?" },
  { question: "What does this feature not do?" },
  { question: "Which requirements are there on speed and languages?" },
  { question: "Is anything still open? For each open point, who decides, by which gate, and what is the default?" },
];

const T = (...turns: number[]) => turns;

/** The brief the pilot's interview leads to, with the turns of the fixture's transcript (a read-back after every 4 answers). */
export const STEPS_BRIEF = {
  title: "Steps",
  domain: {
    summary: "The app counts the user's steps on the phone. It shows today's steps against a daily goal, and the steps of the last 7 days.",
    terms: [
      { term: "goal", definition: "The steps a day the user aims for: 8,000 in this version.", turns: T(5) },
      { term: "no data", definition: "What a day before the first day the phone can answer for shows, never zero steps.", turns: T(9) },
    ],
  },
  expectedResult: [
    { id: "R-1", statement: "The app opens on today's screen, which shows today's steps and keeps them current while the screen is open.", turns: T(3) },
    { id: "R-2", statement: "The screen shows the daily goal and whether it is reached; it is reached when today's steps are at least the goal.", turns: T(3, 5) },
    { id: "R-3", statement: "The screen shows the steps of the last 7 days, today included, each day with whether its goal was met.", turns: T(3) },
    { id: "R-4", statement: "The steps come from the phone's step sensor through a native module the platform team owns, StepSensor.", turns: T(7) },
    { id: "R-5", statement: "A day the phone cannot answer for shows no data, never zero steps, on both platforms.", turns: T(9) },
    { id: "R-6", statement: "When access to motion data is denied, the screen says the steps cannot be counted and how to turn access on, with a Check again action.", turns: T(13) },
    { id: "R-7", statement: "When access is restricted on the device, the screen says so and that the user cannot change it, and the user acknowledges it.", turns: T(13) },
    { id: "R-8", statement: "When the phone has no step sensor, the screen says this phone cannot count steps.", turns: T(15) },
    { id: "R-9", statement: "When reading the steps fails, today's number keeps its last value and a notice offers to try again.", turns: T(15) },
    { id: "R-10", statement: "The texts are in English with an Italian translation, kept in a catalog of translations.", turns: T(19) },
  ],
  guardrails: [{ id: "G-1", statement: "The history covers at most 7 days, today included.", criterion: { metric: "days of history", operator: "<=", value: 7, unit: "days" }, turns: T(3) }],
  outOfScope: [
    { id: "X-1", statement: "Sync between devices.", turns: T(17) },
    { id: "X-2", statement: "Export to a health app.", turns: T(17) },
    { id: "X-3", statement: "Distance or calories.", turns: T(17) },
    { id: "X-4", statement: "Notifications.", turns: T(17) },
    { id: "X-5", statement: "Changing the goal.", turns: T(17) },
  ],
  nonFunctional: [
    { id: "N-1", statement: "Today's steps are refreshed at least every 5 seconds while the screen is open.", criterion: { metric: "time between refreshes of today's steps", operator: "<=", value: 5, unit: "s" }, turns: T(19) },
    { id: "N-2", statement: "A sensor operation that takes more than 5 seconds counts as a failure.", criterion: { metric: "sensor operation time before it counts as failed", operator: "<=", value: 5, unit: "s" }, turns: T(19) },
  ],
  openQuestions: [{ id: "Q-1", question: "Can the user change the goal?", owner: "the product owner", closesAt: "G4", default: "No, the goal stays 8,000 steps.", highRisk: false, about: [], turns: T(23) }],
};

/** The stand-in's answers for the pilot's interview: the questions above in order, then the brief. */
export const stepsInterview: Override = (call) => {
  if (!call.label.endsWith(":steps") && !/:steps:\d+/.test(call.label)) return undefined;
  if (call.label.startsWith("interview.turn:")) {
    const text = call.messages.map((m) => (typeof m.content === "string" ? m.content : "")).join("\n");
    const asked = (text.match(/^\[\d+\] interviewer: /gm) ?? []).length;
    const q = STEPS_QUESTIONS[asked];
    return { label: call.label, output: q ? { done: false, question: q.question, options: q.options ?? [], default: q.default ?? "" } : { done: true, question: "" } };
  }
  if (call.label.startsWith("interview.brief:")) return { label: call.label, output: STEPS_BRIEF };
  return undefined;
};

export const fixtureText =(name: string): string => readFileSync(join(FIXTURE, name), "utf8");
