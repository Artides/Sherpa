import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { BRIEF } from "./support/notes.js";
import { briefed, dataOf, handEdit, IR, type Override } from "./support/stand-in.js";
import { approveAs, OWNER, PORT_OWNER } from "./support/signers.js";
import { pilotSession, STEPS, stepsInterview } from "./support/steps.js";

/** The pilot from its fixture interview to a brief approved at G1 and its domain frozen: where its port is next. */
async function pilotAtPort() {
  const session = pilotSession(stepsInterview);
  const interview = await api.interviewRun(session, "steps", api.interviewFixture(join(STEPS, "fixtures", "interview.yaml")));
  if (!interview.brief || (interview.diagnostics ?? []).length > 0) throw new Error(`the pilot's brief did not pass its checks: ${JSON.stringify(interview)}`);
  await approveAs(session, "G1", "steps");
  await approveAs(session, "G2", "steps.domain");
  const { result } = await api.irFreeze(session, "steps.domain");
  if (result.status !== "pass") throw new Error(`steps.domain did not freeze: ${JSON.stringify(result.layers.at(-1))}`);
  return session;
}

describe("the pilot's interview", () => {
  it("replays its fixture with a read-back after every 4 answers, the options of a question and the developer's confirmations", async () => {
    const session = pilotSession(stepsInterview);
    const out = await api.interviewRun(session, "steps", api.interviewFixture(join(STEPS, "fixtures", "interview.yaml")));
    expect(out.diagnostics).toEqual([]);
    const turns = (parse(readFileSync(join(session.root, ".sherpa/briefs/steps.interview.yaml"), "utf8")) as any).turns;
    const backs = turns.filter((t: any) => t.kind === "readback");
    expect(backs.map((t: any) => t.n)).toEqual([10, 20]);
    expect(backs[0].points.flatMap((p: any) => p.turns)).toEqual([3, 5, 7, 9]);
    expect(backs[1].points.flatMap((p: any) => p.turns)).toEqual([13, 15, 17, 19]);
    expect(turns[10]).toMatchObject({ by: "developer", text: "Yes, that is right." });
    expect(turns[3]).toMatchObject({ by: "interviewer", options: ["A fixed goal of 8,000 steps a day", "A goal each user sets", "No goal in this version"], default: "A fixed goal of 8,000 steps a day" });
    expect(turns[3].text).toContain("1. A fixed goal of 8,000 steps a day (default)");
  });
});

describe("an interview with options and read-backs (0081)", () => {
  it("records an answer by number or 'default' with the option it picks, and an answer in words as it is", async () => {
    const session = pilotSession(stepsInterview);
    const answers = ["Today's steps, the goal and the week.", "2", "From the phone.", "default"];
    const out = await api.interviewRun(session, "steps", { request: "A step counter.", answers });
    expect(out.question).toMatch(/^Here is what I understood so far/);
    const turns = (parse(readFileSync(join(session.root, ".sherpa/briefs/steps.interview.yaml"), "utf8")) as any).turns;
    expect(turns[4]).toMatchObject({ by: "developer", text: "2", chose: "A goal each user sets" });
    expect(turns[8]).toMatchObject({ by: "developer", text: "default", chose: "No data" });
    expect(turns[2].chose).toBeUndefined();
  });

  it("refuses a read-back that cites a turn that is not the developer's, asks once more, and leaves out what still does", async () => {
    const asked: string[] = [];
    const session = pilotSession((call) => {
      if (call.label.startsWith("interview.readback:")) {
        asked.push(call.label);
        const wrong = { statement: "The interviewer asked about the goal.", turns: [4] };
        const right = { statement: "The goal is fixed.", turns: [5] };
        return { label: call.label, output: { points: asked.length === 1 ? [wrong] : [right, wrong] } };
      }
      return stepsInterview(call);
    });
    const out = await api.interviewRun(session, "steps", { request: "A step counter.", answers: ["a", "b", "c", "d"] });
    expect(asked).toEqual(["interview.readback:steps:10", "interview.readback:steps:10:2"]);
    const second = session.provider.calls.find((c) => c.label === "interview.readback:steps:10:2")!;
    expect(String(second.messages[0]!.content)).toMatch(/refused your earlier read-back.*"The interviewer asked about the goal." cites 4/s);
    expect(out.question).toBe("Here is what I understood so far. Say whether it is right, and correct what is not.\n1. The goal is fixed. (turns 5)");
  });

  it("reads nothing back when the config sets no read-back", async () => {
    const session = pilotSession(stepsInterview);
    const config = join(session.root, ".sherpa/config.yaml");
    writeFileSync(config, readFileSync(config, "utf8").replace("  interviewReadBack: 4\n", ""));
    await api.interviewRun(session, "steps", { request: "A step counter.", answers: ["a", "b", "c", "d", "e"] });
    expect(session.provider.calls.some((c) => c.label.startsWith("interview.readback:"))).toBe(false);
  });
});

describe("G0's case of the interviewer, notes-interview-vague (0081)", () => {
  /** An interviewer for the vague developer: 9 questions (the last on delivery), with options when `options`, and a brief that keeps or invents. */
  const vague = (options: boolean, invents: boolean): Override => (call) => {
    if (call.label.startsWith("interview.turn:vague:")) {
      const asked = (dataOf(call)[0]!.text.match(/^\[\d+\] interviewer: /gm) ?? []).length;
      // The ninth question is the delivery (M17), asked with its two options; the vague developer takes the default.
      if (asked >= 9) return { label: call.label, output: { done: true, question: "" } };
      return { label: call.label, output: { done: false, question: `Question ${asked + 1}?`, options: options ? ["Yes", "No"] : [], default: options ? "No" : "" } };
    }
    if (call.label.startsWith("interview.brief:vague:")) {
      const s = (id: string, turns: number[]) => ({ id, statement: `Statement ${id}.`, turns });
      const q = (id: string, turns: number[]) => ({ id, question: "Who decides?", owner: "the developer", closesAt: "G2", default: "No.", highRisk: false, about: [], turns });
      // The developer's last answer, to the delivery question: each target delivered as an app, the default.
      const last = Number(/^\[(\d+)\] interviewer: Question 9\?/m.exec(dataOf(call)[0]!.text)?.[1] ?? 0) + 1;
      const delivery = invents ? {} : { delivery: ["ios", "android"].map((target) => ({ target, form: "app", turns: [last] })) };
      return {
        label: call.label,
        output: { ...BRIEF, expectedResult: [s("R-1", [1, 3]), s("R-2", [5, 11]), s("R-3", [19, 21]), ...(invents ? [s("R-4", [15])] : [])], openQuestions: [q("Q-1", [7]), ...(invents ? [] : [q("Q-2", [14, 15])])], ...delivery },
      };
    }
    return undefined;
  };

  it("scores by program the options, the read-backs, the unknowns kept open and the defaults kept", async () => {
    const session = await briefed(vague(true, false));
    const result = (await api.evalRun(session, { cases: ["notes-interview-vague"] })) as any;
    const [c] = result.cases;
    expect(c).toMatchObject({ id: "notes-interview-vague", kind: "interview", failed: [], brief: "written", questions: 9, unknownsNotOpen: [], metrics: { options: 1, readBack: 1, unknownsOpen: 1, defaultsKept: 1, delivery: 1 } });
    expect(c.readBacks).toEqual([{ n: 8, missing: [] }, { n: 16, missing: [] }, { n: 24, missing: [] }]);
    expect(result.summary).toMatchObject({ interviewOptions: 1, interviewReadBack: 1, interviewUnknownsOpen: 1 });
  });

  it("fails an interviewer that offers no options and turns an unknown into a requirement", async () => {
    const session = await briefed(vague(false, true));
    const [c] = ((await api.evalRun(session, { cases: ["notes-interview-vague"] })) as any).cases;
    expect(c.metrics).toMatchObject({ options: 0, readBack: 1, unknownsOpen: 0.5, defaultsKept: null });
    expect(c.unknownsNotOpen).toEqual([15]);
    expect(c.failed).toEqual(["options is 0 and the case asks for at least 0.8", "unknownsOpen is 0.5 and the case asks for at least 1", "delivery is 0 and the case asks for at least 1"]);
  });
});

describe("the pilot's port: its exception packet is signed by its port owner (M10)", () => {
  let session: Awaited<ReturnType<typeof pilotAtPort>>;
  beforeAll(async () => {
    session = await pilotAtPort();
    api.irLink(session.root);
  });

  it("shows a packet in words (packet/language) that says why a person signs and who", async () => {
    const { packet, result } = await api.gatePacket(session, "G2", "steps.step-sensor");
    expect(result.layers.at(-1)!.name).toBe("human");
    expect((packet as any).exception.reasons.join(" ")).toMatch(/high risk.*port to code people write \(rung L4\)/s);
    expect((packet as any).exception.signer).toMatch(/port owner/);
    // The human layer shows a packet only when packet/language passes it.
    expect((packet as any).unrendered).toEqual([]);
  });

  it("refuses the approval of an owner who is not its port owner, and the port does not freeze", async () => {
    await expect(approveAs(session, "G2", "steps.step-sensor", OWNER)).rejects.toThrow(/none of the roles that may approve G2 on steps.step-sensor: port-owner:steps.step-sensor/);
    const { result, frozen } = await api.irFreeze(session, "steps.step-sensor");
    expect(frozen).toBeUndefined();
    expect(result.status).not.toBe("pass");
  });

  it("freezes on the port owner's approval, and the policy refuses to attest it (P6)", async () => {
    await approveAs(session, "G2", "steps.step-sensor", PORT_OWNER);
    const { result, frozen } = await api.irFreeze(session, "steps.step-sensor");
    expect(result.status).toBe("pass");
    expect(frozen!.approval).toMatch(/^G2-steps.step-sensor-/);
    const [verdict] = api.policyShow(session.root, "steps.step-sensor");
    expect(verdict!.verdict).toBe("refuse");
    expect(verdict!.conditions.find((c) => c.id === "P6")!.holds).toBe("fails");
  });
});

describe("the negative tests of M6 and M7, on the pilot", () => {
  it("a draft of the port edited outside the engine fails G2 with ir/hand-edited", async () => {
    const session = await pilotAtPort();
    api.irLink(session.root);
    handEdit(session.root, IR("step-sensor.port"), (d) => (d.operations[2].description = "Gives the steps of the last days."));
    const result = await api.gateRun(session, "G2", "steps.step-sensor");
    expect(result.layers[0]!.diagnostics.map((d: any) => d.ruleId)).toContain("ir/hand-edited");
  });
});
