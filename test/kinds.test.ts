import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse, stringify } from "yaml";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { CASE_ROLES, ROLE_PROMPTS, loadCases } from "../src/core/eval/run.js";
import { frozenSample } from "./support/code-side.js";

const ENGINE_CASES = join(__dirname, "..", "evals", "cases");
const caseOf = (name: string) => parse(readFileSync(join(ENGINE_CASES, `${name}.yaml`), "utf8"));
/**
 * The engine's case as it is, but for its seeded edit of a generated file: the stand-in's files are stubs, not the sample's,
 * so the seed is a line added to the stub. What the role answers is the stand-in's.
 */
function onStubs(root: string, name: string): Record<string, unknown> {
  const c = caseOf(name);
  if (!c.edits?.[0]?.file?.startsWith("generated/")) return c;
  const file = c.edits[0].file as string;
  const text = readFileSync(join(root, file), "utf8");
  return { ...c, edits: [{ file, find: text, replace: `${text}Button(Strings.retry) // seeded\n` }] };
}
const VIEW = "Sources/NotesFeature/NoteListView.swift";
const USE_CASE = "Sources/NotesFeature/CreateNote.swift";

describe("the new kinds of G0 case (0077)", () => {
  it("the engine's suite has a case for each, and every role that judges or writes is measured by one", () => {
    const kinds = new Set(loadCases(process.cwd()).map((c) => c["kind"]));
    for (const kind of ["skill", "risk", "write", "repair"]) expect(kinds.has(kind), kind).toBe(true);
    // The interviewer too, by the interview case (0081), besides the person who reads the brief at G1.
    const measured = new Set([...kinds].flatMap((k) => CASE_ROLES[k as string] ?? []));
    expect(Object.keys(ROLE_PROMPTS).filter((r) => !measured.has(r))).toEqual([]);
  });

  it("scores the verifier at G3, the high-risk reviewer and the IR writer by their labels, each on a copy", async () => {
    const session = await frozenSample((call) => {
      if (call.label === `g3.skill:notes.feature@ios:${VIEW}:IOS-S1`) return { label: call.label, output: { holds: false, quote: "Button(Strings.retry)", reason: "the retry action carries no identifier" } };
      if (call.label === "g2.risk:notes.feature")
        return { label: call.label, output: { findings: [{ element: "storeIt", area: "contract", source: "notes.feature", quote: "errors: {Unavailable: ValidationFailed}", blocking: true, reason: "a store that does not answer is reported as invalid input" }] } };
      return undefined;
    });
    await api.generateRun(session, "ios");
    const dir = join(session.root, ".sherpa/evals/cases");
    mkdirSync(dir, { recursive: true });
    for (const name of ["notes-verify-skill-seeded", "notes-risk-seeded", "notes-write-golden"]) writeFileSync(join(dir, `${name}.yaml`), stringify(onStubs(session.root, name)));
    const result = (await api.evalRun(session, { projectOnly: true })) as any;
    const by = Object.fromEntries(result.cases.map((c: any) => [c.id, c]));
    expect(by["notes-verify-skill-seeded"].failed).toEqual([]);
    expect(by["notes-verify-skill-seeded"].found).toEqual([`blocking g3.skill:IOS-S1:${VIEW}`]);
    expect(by["notes-verify-skill-seeded"].metrics).toMatchObject({ recall: 1, agreement: 1, falseAlarms: 0 });
    expect(by["notes-risk-seeded"].found).toEqual(["blocking g2.risk:contract:storeIt"]);
    expect(by["notes-risk-seeded"].metrics).toMatchObject({ recall: 1, agreement: 1 });
    const write = by["notes-write-golden"];
    expect(write.metrics).toMatchObject({ recall: 1 });
    // The golden scenarios that ran on the written feature are reported, with no floor.
    expect(write.found.filter((f: string) => f.includes("golden:")).length).toBeGreaterThan(5);
    expect(result.summary).toMatchObject({ skillAgreement: 1, riskRecall: 1, writeRecall: 1 });
    expect(result.summary.repairAgreement).toBeUndefined();
    // The project's IR is as it was: the writer wrote on a copy.
    expect(api.irCheck(session.root).diagnostics.filter((d) => d.severity === "error")).toEqual([]);
  }, 180_000);

  it("scores the escalation implementer: a seeded break the lock accepts, repaired by that role alone", async () => {
    let turn = 0;
    let original = "";
    const session = await frozenSample((call) => {
      if (!call.label.startsWith("repair:")) return undefined;
      return turn++ === 0 ? { label: call.label, toolCalls: [{ name: "write_unit", input: { path: USE_CASE, content: original } }] } : { label: call.label, text: "done" };
    });
    await api.generateRun(session, "ios");
    original = readFileSync(join(session.root, "generated/ios", USE_CASE), "utf8");
    // The stand-in build sees no meaning: the seeded break fails the next build once, as a real test of the error would.
    const exec = session.exec!;
    let fails = 1;
    session.exec = async (program, args, options) => {
      const build = args[0] === "build-for-testing";
      if (build && fails > 0) {
        fails--;
        return { code: 1, output: `${USE_CASE}:32:1: error: seeded failure`, timedOut: false };
      }
      return exec(program, args, options);
    };
    const dir = join(session.root, ".sherpa/evals/cases");
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "repair.yaml"), stringify(onStubs(session.root, "notes-repair-seeded")));
    const result = (await api.evalRun(session, { projectOnly: true })) as any;
    const [repair] = result.cases;
    expect(repair.failed).toEqual([]);
    expect(repair.found).toEqual(["advisory passed:notes.feature", "advisory wrote:notes.feature/useCase/createNote"]);
    expect(repair.metrics).toMatchObject({ agreement: 1 });
    expect(result.summary.repairAgreement).toBe(1);
  }, 180_000);
});
