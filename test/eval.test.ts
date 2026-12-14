import { existsSync, mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { frozenSample, writtenFrom } from "./support/code-side.js";
import { standIn, type Override } from "./support/stand-in.js";
import { OWNER, REVIEWER, STRANGER } from "./support/signers.js";

/** What the stand-in answers differently, set by each test as it goes. */
interface Mode {
  ruleViolation?: { rule: string; element: string; quote: string };
  guess?: string;
  /** How many times the build fails before it passes. */
  buildFails?: number;
}

/** The sample frozen up to the feature, with three golden cases of its own: one that generates, one for the verifier, one for the probe. */
async function suite() {
  const mode: Mode = {};
  let inner: ReturnType<typeof standIn> | undefined;
  const at: { root?: string } = {};
  const override: Override = (call) => {
    if (mode.ruleViolation && call.label === `g2.rule:notes.feature:${mode.ruleViolation.rule}`) return { label: call.label, output: { subjects: [{ verdict: "breaks", element: mode.ruleViolation.element, quote: mode.ruleViolation.quote, reason: "seeded" }] } };
    if (mode.guess && call.label.startsWith("g2.probe:notes.feature:")) {
      inner ??= standIn(at.root!);
      const output = JSON.parse(JSON.stringify((inner as any).respond(call).output));
      output.guesses = [{ element: mode.guess, checked: "none settles it", question: "The description and the target of the transition disagree: which one holds?", observable: "two outcomes", blocking: true }];
      return { label: call.label, output };
    }
    if (call.label.startsWith("implement:")) return writtenFrom(call);
    return undefined;
  };
  const session = await frozenSample(override);
  at.root = session.root;
  const build = session.tools.exec;
  session.exec = async (program, args, options) => {
    const isBuild = args[0] === "build-for-testing" || args.some((a) => /:sherpaBuild$/.test(a));
    if (isBuild && (mode.buildFails ?? 0) > 0) {
      mode.buildFails! -= 1;
      return { code: 1, output: "Sources/NotesDomain/Note.swift:3:1: error: seeded build failure", timedOut: false };
    }
    return build(program, args, options);
  };
  const dir = join(session.root, ".sherpa/evals/cases");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "generate.yaml"), stringify({ id: "generate", title: "The sample from nothing", kind: "generate", targets: ["ios"], expect: { testPassRate: 1, specGapsPerIr: 0 } }));
  writeFileSync(
    join(dir, "verifier.yaml"),
    stringify({
      id: "verifier",
      title: "A notice without a way forward",
      kind: "verifier",
      artifact: "notes.feature",
      edits: [{ file: ".sherpa/ir/notes.feature.yaml", find: "title: Load failure", replace: "title: Load failure, seeded" }],
      labels: [
        { match: "^g2\\.rule:TR-2:loadError$", expect: "present", severity: "blocking" },
        { match: "^g2\\.rule:TR-2:storageNotice$", expect: "absent" },
      ],
      expect: { agreement: 1 },
    }),
  );
  writeFileSync(
    join(dir, "probe.yaml"),
    stringify({ id: "probe", title: "A transition that says two things", kind: "probe", artifact: "notes.feature", labels: [{ match: "^g2\\.guess:reportSaveFailure$", expect: "present" }], expect: { recall: 1 } }),
  );
  return { session, mode };
}

const run = (session: api.Session, more: Record<string, unknown> = {}) => api.evalRun(session, { projectOnly: true, ...more }) as Promise<any>;
const seeded = { ruleViolation: { rule: "TR-2", element: "loadError", quote: "title: Load failure, seeded" }, guess: "reportSaveFailure" };

describe("G0, the eval suite", () => {
  it("runs each golden case on its own copy, scores it and adds up what it cost", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    const result = await run(session);
    expect(result.status).toBe("pass");
    expect(result.cases.map((c: any) => [c.id, c.kind, c.failed])).toEqual([["generate", "generate", []], ["probe", "probe", []], ["verifier", "verifier", []]]);
    const [generate, probe, verifier] = result.cases;
    expect(generate.metrics).toMatchObject({ firstPassBuildRate: 1, testPassRate: 1, specGapsPerIr: 0, doneRate: 1 });
    expect(generate.targets.ios).toMatchObject({ irs: 3, firstPass: 3, gaps: 0, statuses: { "notes.domain": "done", "notes.note-store": "done", "notes.feature": "done" } });
    expect(generate.targets.ios.tests).toBeGreaterThan(10);
    expect(generate.calls).toBe(10);
    expect(probe.metrics).toMatchObject({ recall: 1, agreement: 1 });
    expect(probe.found).toEqual(["blocking g2.guess:reportSaveFailure"]);
    expect(verifier.metrics).toMatchObject({ agreement: 1, recall: 1, falseAlarms: 0 });
    expect(verifier.labels[0]).toMatchObject({ expect: "present", agrees: true, found: ["g2.rule:TR-2:loadError"] });
    expect(result.summary).toMatchObject({ firstPassBuildRate: 1, testPassRate: 1, specGapsPerIr: 0, verifierAgreement: 1, probeRecall: 1 });
    expect(typeof result.summary.costPerIr).toBe("number");
    // The project itself is untouched: the cases ran on copies, and the copies are gone.
    expect(existsSync(join(session.root, "generated"))).toBe(false);
    expect(readFileSync(join(session.root, ".sherpa/ir/notes.feature.yaml"), "utf8")).not.toContain("seeded");
    expect(parse(readFileSync(join(session.root, ".sherpa/reports/eval.yaml"), "utf8")).summary).toEqual(result.summary);
    expect(result.cases.every((c: any) => c.workspace === undefined)).toBe(true);
  });

  it("fails a case that misses its own floor: a seeded defect the verifier does not find, a seeded ambiguity the probe misses", async () => {
    const { session } = await suite();
    const result = await run(session);
    expect(result.status).toBe("fail");
    expect(result.failed).toEqual(["probe: recall is 0 and the case asks for at least 1", "verifier: agreement is 0.5 and the case asks for at least 1"]);
    expect(result.cases.find((c: any) => c.id === "verifier").labels.map((l: any) => l.agrees)).toEqual([false, true]);
    expect(() => api.evalCheck(session.root)).not.toThrow();
    await expect(run(session, { accept: OWNER })).rejects.toThrow(/did not pass, so there is nothing to accept/);
  });

  it("counts a finding the labels say is not there as a false alarm", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, { ...seeded, ruleViolation: { rule: "TR-2", element: "storageNotice", quote: "id: storageNotice" } });
    const result = await run(session, { cases: ["verifier"] });
    const verifier = result.cases[0];
    expect(verifier.metrics).toMatchObject({ agreement: 0, recall: 0, falseAlarms: 1 });
    expect(result.partial).toBe(true);
  });

  it("a person accepts a passing result as the baseline; a part of the suite cannot be accepted", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    // The sample is committed with the baseline a person accepted; this project starts without one.
    rmSync(join(session.root, ".sherpa", "evals", "baseline.yaml"), { force: true });
    expect(api.evalCheck(session.root)).toMatchObject({ ok: false, changed: ["no baseline"], baseline: null, cases: expect.arrayContaining(["generate", "probe", "verifier"]) });
    await expect(run(session, { cases: ["probe"], accept: OWNER })).rejects.toThrow(/a part of the suite cannot be accepted/);
    await expect(run(session, { accept: STRANGER })).rejects.toThrow(/only an owner accepts the baseline of G0/);
    await expect(run(session, { accept: REVIEWER })).rejects.toThrow(/only an owner accepts the baseline of G0/);
    const result = await run(session, { accept: OWNER });
    expect(result.accepted).toBe(".sherpa/evals/baseline.yaml");
    const baseline = parse(readFileSync(join(session.root, result.accepted), "utf8"));
    expect(baseline).toMatchObject({ acceptedBy: "sample-developer", summary: result.summary, models: { implementer: "claude-haiku-5-5", irWriter: "claude-opus-5-5" } });
    expect(Object.keys(baseline.fingerprint).sort()).toEqual(["cases", "models", "packs", "profiles", "prompts", "rules", "schemas"]);
    expect(api.evalCheck(session.root)).toMatchObject({ ok: true, changed: [] });
    // The next run is compared with it.
    const again = await run(session);
    expect(again.baseline).toMatchObject({ acceptedBy: "sample-developer", changed: [] });
    expect(again.regressed).toEqual([]);
    // About 26 s alone; under the whole suite in parallel it passed 60 s (M6b).
  }, 180000);

  it("says which of the things G0 watches changed since the baseline: a rule, a pack, a model", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    await run(session, { accept: OWNER });
    const rules = join(session.root, ".sherpa/rules/spec.yaml");
    const original = readFileSync(rules, "utf8");
    writeFileSync(rules, original.replace("offers a way forward", "offers a clear way forward"));
    expect(api.evalCheck(session.root)).toMatchObject({ ok: false, changed: ["rules"] });
    writeFileSync(rules, original);
    const skill = join(session.root, ".sherpa/packs/ios/skills/implementer.md");
    writeFileSync(skill, `${readFileSync(skill, "utf8")}\nOne more line of guidance.\n`);
    expect(api.evalCheck(session.root).changed).toEqual(["packs"]);
    const config = join(session.root, ".sherpa/config.yaml");
    writeFileSync(config, readFileSync(config, "utf8").replace("implementer: {model: claude-haiku-5-5", "implementer: {model: claude-sonnet-5-5"));
    expect(api.evalCheck(session.root).changed).toEqual(["packs", "models", "role:implementer"]);
  });

  it("a model the accepted baseline did not measure is not used for real until G0 ran with it", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    await run(session, { accept: OWNER });
    // Without a stand-in, a session takes the provider the configuration names.
    await expect(api.contextOf({ root: session.root })).resolves.toBeDefined();
    const config = join(session.root, ".sherpa/config.yaml");
    writeFileSync(config, readFileSync(config, "utf8").replace("implementer: {model: claude-haiku-5-5", "implementer: {model: claude-sonnet-5-5"));
    await expect(api.contextOf({ root: session.root })).rejects.toThrow(/G0: implementer names claude-sonnet-5-5 and the accepted baseline has claude-haiku-5-5/);
    // The eval suite itself runs with the new model: that is how it gets measured.
    await expect(api.contextOf({ root: session.root, evaluating: true })).resolves.toBeDefined();
  });

  it("a regression against the accepted baseline fails G0 and cannot be accepted", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    await run(session, { accept: OWNER });
    // The verifier no longer finds the seeded defect. The case sets no floor of its own now: only the baseline can say it got worse.
    const path = join(session.root, ".sherpa/evals/cases/verifier.yaml");
    const { expect: _floor, ...withoutFloor } = parse(readFileSync(path, "utf8"));
    writeFileSync(path, stringify(withoutFloor));
    delete mode.ruleViolation;
    const worse = await run(session);
    expect(worse.failed).toEqual([]);
    expect(worse.summary.verifierAgreement).toBe(0.5);
    expect(worse.status).toBe("fail");
    expect(worse.regressed).toEqual(["verifierAgreement fell from 1 to 0.5 (more than 0.15 below the accepted baseline)"]);
    await expect(run(session, { accept: OWNER })).rejects.toThrow(/verifierAgreement fell/);
    // The baseline is still the one that was accepted.
    expect(parse(readFileSync(join(session.root, ".sherpa/evals/baseline.yaml"), "utf8")).summary.verifierAgreement).toBe(1);
  });

  it("refuses a case it cannot run as written: an unknown case, an edit that does not find its text", async () => {
    const { session } = await suite();
    await expect(run(session, { cases: ["nothing"] })).rejects.toThrow(/there is no eval case nothing; there are: generate, probe, verifier/);
    const path = join(session.root, ".sherpa/evals/cases/verifier.yaml");
    const written = parse(readFileSync(path, "utf8"));
    written.edits[0].find = "title: A text that is not there";
    writeFileSync(path, stringify(written));
    const result = await run(session, { cases: ["verifier"] });
    expect(result.status).toBe("fail");
    expect(result.failed[0]).toMatch(/the case did not run: the case verifier edits .sherpa\/ir\/notes.feature.yaml at a text that occurs 0 time\(s\)/);
  });
});

describe("G0's cost against the baseline", () => {
  it("is compared over the cases both runs have: a case added since is not a rise", async () => {
    const { regressions } = await import("../src/core/eval/run.js");
    const baseline = { summary: { costPerIr: 0.01 }, cases: [{ id: "a", metrics: { costPerIr: 0.01 } }] };
    const added = [{ id: "a", metrics: { costPerIr: 0.012 } }, { id: "b", metrics: { costPerIr: 0.5 } }];
    expect(regressions({ costPerIr: 0.256 }, baseline, added)).toEqual([]);
    const dearer = [{ id: "a", metrics: { costPerIr: 0.02 } }, { id: "b", metrics: { costPerIr: 0.5 } }];
    expect(regressions({ costPerIr: 0.26 }, baseline, dearer)).toEqual(["costPerIr rose from $0.01 to $0.02 (more than 50% above the accepted baseline)"]);
  });
});

describe("the canary of G0 (0072)", () => {
  it("runs the judges' cases again, accepts nothing, and makes P7 fail for a role whose case fell", async () => {
    const { session, mode } = await suite();
    Object.assign(mode, seeded);
    await run(session, { accept: OWNER });
    const baseline = readFileSync(join(session.root, ".sherpa/evals/baseline.yaml"), "utf8");
    const quiet = await api.evalCanary(session, { projectOnly: true });
    // The generate case is not a judge's: the canary leaves it out.
    expect(quiet.canary.cases.map((c) => c.id)).toEqual(["probe", "verifier"]);
    expect(quiet.canary).toMatchObject({ status: "pass", roles: {} });
    // The probe misses the seeded ambiguity now, under the same model ID.
    mode.guess = undefined;
    const loud = await api.evalCanary(session, { projectOnly: true });
    expect(loud.canary.status).toBe("fail");
    expect(loud.canary.roles["implementerProxy"]).toEqual(["probe: recall is 0 and the case asks for at least 1", "probe: agreement fell from 1 to 0", "probe: recall fell from 1 to 0"]);
    expect(readFileSync(join(session.root, ".sherpa/evals/baseline.yaml"), "utf8")).toBe(baseline);
    const { judgesOf } = await import("../src/core/policy.js");
    const [probe] = judgesOf(session.root, ["implementerProxy"]);
    expect(probe).toMatchObject({ state: "drifted", evidence: expect.stringMatching(/^the canary of .* found probe: recall is 0/) });
    // `--case` narrows the canary to the cases named; the interview case measures the interviewer.
    const narrow = await api.evalCanary(session, { projectOnly: true, cases: ["verifier"] });
    expect(narrow.canary.cases.map((c) => c.id)).toEqual(["verifier"]);
    const { CASE_ROLES } = await import("../src/core/eval/run.js");
    expect(CASE_ROLES["interview"]).toEqual(["interviewer"]);
  });
});
