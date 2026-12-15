import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import type { Exec } from "../src/core/generate/adapter.js";
import { mergeFindings, settle } from "../src/core/gates/findings.js";
import { climb, type RungAnswer } from "../src/core/hand/hand.js";
import { fakeTools, frozenSample, type FakeTools } from "./support/code-side.js";
import { NOW, freeze } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

const GEN = "generated/ios";
const UNIT = "Sources/NotesFeature/CreateNote.swift";
const BY_HAND = "// tuned by hand";
type S = Awaited<ReturnType<typeof frozenSample>>;

const text = (root: string, path: string) => readFileSync(join(root, path), "utf8");
const lockOf = (root: string) => JSON.parse(text(root, `${GEN}/sherpa.lock.json`));
const handOf = (root: string) => parse(text(root, ".sherpa/units/ios.yaml"));
const implementCalls = (session: S) => session.provider.calls.filter((c) => c.label.startsWith("implement:")).length;
const stateOf = (root: string, path = UNIT) => api.generatePlan(root, "ios").units.find((u) => u["path"] === path)!["state"];
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers.flatMap((l) => l.diagnostics.map((d) => d.ruleId));

function snapshot(dir: string, under = ""): Record<string, string> {
  const out: Record<string, string> = {};
  for (const name of readdirSync(dir).sort()) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) Object.assign(out, snapshot(full, `${under}${name}/`));
    else out[`${under}${name}`] = readFileSync(full, "utf8");
  }
  return out;
}

/** A person's edit before the first traced region: the IR does not see it, and a model writing the file again drops it. */
function editOutside(root: string, path = UNIT): void {
  const full = join(root, GEN, path);
  const lines = readFileSync(full, "utf8").split("\n");
  lines.splice(1, 0, BY_HAND);
  writeFileSync(full, lines.join("\n"));
}

/** A person's edit inside a traced region: a model writing the file again changes that region. */
function editInside(root: string, path = UNIT): void {
  const full = join(root, GEN, path);
  writeFileSync(full, readFileSync(full, "utf8").replace(/(\/\/ sherpa:[\w.-]+\n[^\n]*)/, `$1 ${BY_HAND}`));
}

/** A new implementer guide: the key of every model unit changes, and so the key a person's code was checked under. */
function newGuide(root: string): void {
  const path = join(root, ".sherpa/packs/ios/skills/implementer.md");
  writeFileSync(path, `${readFileSync(path, "utf8")}\n- Prefer early returns.\n`);
}

let base: S;

/** A fresh copy of the sample generated for both targets, with its own build stand-ins. */
function copy(): S & { contractFails: { on: boolean } } {
  const root = mkdtempSync(join(tmpdir(), "sherpa-hand-"));
  cpSync(base.root, root, { recursive: true });
  const tools: FakeTools = fakeTools(root);
  const contractFails = { on: false };
  // The tests fail while the contract changed and the tree holds the person's bytes: what code that fails the new contract does.
  const exec: Exec = async (program, args, options) => {
    const result = await tools.exec(program, args, options);
    if (tools.ran.at(-1) === "test" && args.some((a) => a.includes("NotesFeatureTests")) && contractFails.on && readFileSync(join(root, GEN, UNIT), "utf8").includes(BY_HAND)) return { code: 1, output: "Test Case '-[NotesFeatureTests.NotesFeatureScenarioTests test_walk_1]' failed (0.001 seconds).", timedOut: false };
    return result;
  };
  return Object.assign({ ...base, root, exec, tools, contractFails }) as S & { contractFails: { on: boolean } };
}

beforeAll(async () => {
  base = await frozenSample();
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
}, 600_000);

describe("code people write: the negative tests of M12", () => {
  it("an edit by hand nobody approved fails G4; declared as work in progress it passes the hook and still fails G3 and G4", async () => {
    const s = copy();
    editOutside(s.root);
    expect(api.driftCheck(s.root, "ios").ok).toBe(false);
    expect(rules(await api.gateRun(s, "G4", "notes.app"))).toContain("g4/drift");
    expect(api.handDeclare(s.root, "ios", UNIT, "tuning the save", NOW())).toEqual({ path: UNIT, state: "in-change" });
    expect(api.driftCheck(s.root, "ios").ok).toBe(true);
    expect(rules(await api.gateRun(s, "G3", "notes.feature@ios"))).toContain("generated/in-change");
    expect(rules(await api.gateRun(s, "G4", "notes.app"))).toContain("g4/in-change");
  });

  it("a template, a data file or a test is never approvable as code people write", async () => {
    const s = copy();
    const units = api.generatePlan(s.root, "ios").units.filter((u) => String(u["unit"]).startsWith("notes.feature/"));
    const template = units.find((u) => u["writer"] === "template" && !String(u["path"]).startsWith("Tests/"))!;
    const data = units.find((u) => u["writer"] === "data")!;
    const test = units.find((u) => u["writer"] !== "data" && String(u["path"]).startsWith("Tests/"))!;
    for (const u of [template, data, test]) {
      editOutside(s.root, u["path"] as string);
      await expect(api.handAdopt(s, "ios", u["path"] as string, { rung: "unit", reason: "pack-gap", key: OWNER })).rejects.toThrow(/^refused: .*(template|data|test)/);
      await expect(api.handAdopt(s, "ios", u["path"] as string, { rung: "seed", key: OWNER })).rejects.toThrow(/^refused/);
      expect(() => api.handDeclare(s.root, "ios", u["path"] as string)).toThrow(/^refused/);
    }
    expect(existsSync(join(s.root, ".sherpa/units/ios.yaml"))).toBe(false);
  });

  it("a unit with the reason ir-gap is refused and goes back to the backport; a unit with no reason is refused", async () => {
    const s = copy();
    editOutside(s.root);
    await expect(api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "ir-gap", key: OWNER })).rejects.toThrow(/backport/);
    await expect(api.handAdopt(s, "ios", UNIT, { rung: "unit", key: OWNER })).rejects.toThrow(/needs a reason/);
    await expect(api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "taste", key: OWNER })).rejects.toThrow(/not a reason/);
    expect(stateOf(s.root)).toBe("edited");
  });

  it("keep on code that fails the new contract is refused; the escalation leaves the stub in the tree and a proposal aside", async () => {
    const s = copy();
    editOutside(s.root);
    const record = await api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "pack-gap", key: OWNER });
    expect(record).toMatchObject({ rung: "unit", reason: "pack-gap", owner: "sample-developer", status: "current" });
    expect(stateOf(s.root)).toBe("person");
    newGuide(s.root);
    s.contractFails.on = true;
    expect(stateOf(s.root)).toBe("needs-revalidation");
    // Waiting to be checked again blocks no commit.
    expect(api.driftCheck(s.root, "ios").ok).toBe(true);
    const result = await api.generateRun(s, "ios");
    expect(result.ok).toBe(false);
    const feature = result.irs.find((o) => o.ir === "notes.feature")!;
    expect(feature.status).toBe("needs-human");
    expect(feature.escalations).toEqual([{ unit: "notes.feature/useCase/createNote", path: UNIT, kind: "contract", default: "accept" }]);
    expect(text(s.root, `${GEN}/${UNIT}`)).toContain("sherpa: not generated");
    expect(existsSync(join(s.root, ".sherpa/units/ios/proposals", UNIT))).toBe(true);
    expect(handOf(s.root).files[UNIT]).toMatchObject({ status: "escalated", escalation: { kind: "contract", proposalPasses: true, default: "accept", options: ["keep", "accept", "adapt"] } });
    expect(rules(await api.gateRun(s, "G3", "notes.feature@ios"))).toEqual(expect.arrayContaining(["generated/stub", "hand/escalation"]));
    // Nothing is written for the IR while its owner has not decided.
    const calls = implementCalls(s);
    expect((await api.generateRun(s, "ios")).irs.find((o) => o.ir === "notes.feature")!.status).toBe("needs-human");
    expect(implementCalls(s)).toBe(calls);

    await expect(api.handDecide(s, "ios", UNIT, "keep", OWNER)).rejects.toThrow(/refused: keep puts back code that fails the new contract/);
    expect(text(s.root, `${GEN}/${UNIT}`)).toContain("sherpa: not generated");
    expect(handOf(s.root).files[UNIT].status).toBe("escalated");
    await api.handDecide(s, "ios", UNIT, "accept", OWNER);
    expect(stateOf(s.root)).toBe("current");
    expect(handOf(s.root).files[UNIT]).toBeUndefined();
    expect(lockOf(s.root).files[UNIT].origin).toBeUndefined();
  });

  it("a unit changed after its approval fails the hook, G3 and G4; so does a record whose signature no longer holds", async () => {
    const s = copy();
    editOutside(s.root);
    await api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "platform-quirk", key: OWNER });
    expect(api.driftCheck(s.root, "ios").ok).toBe(true);
    const approved = text(s.root, `${GEN}/${UNIT}`);
    writeFileSync(join(s.root, GEN, UNIT), `${approved}// and once more\n`);
    expect(stateOf(s.root)).toBe("edited");
    expect(api.driftCheck(s.root, "ios").ok).toBe(false);
    expect(rules(await api.gateRun(s, "G3", "notes.feature@ios"))).toContain("generated/edited");
    expect(rules(await api.gateRun(s, "G4", "notes.app"))).toContain("g4/drift");
    // The canonical copy puts the approved bytes back, with no model.
    expect(api.driftRestore(s.root, "ios").restored).toEqual([`${GEN}/${UNIT}`]);
    expect(stateOf(s.root)).toBe("person");
    // A record edited by hand: its reason changed, the signature no longer holds.
    const path = join(s.root, ".sherpa/units/ios.yaml");
    writeFileSync(path, readFileSync(path, "utf8").replace("reason: platform-quirk", "reason: neutral"));
    expect(stateOf(s.root)).toBe("edited");
    expect(api.driftCheck(s.root, "ios").ok).toBe(false);
    expect(rules(await api.gateRun(s, "G3", "notes.feature@ios"))).toEqual(expect.arrayContaining(["generated/edited", "hand/record"]));
  });

  it("a seed that diverges from the IR on a walk is never adopted, and once adopted it is stale, never current, when it stops passing", async () => {
    const s = copy();
    editOutside(s.root);
    s.contractFails.on = true;
    await expect(api.handAdopt(s, "ios", UNIT, { rung: "seed", key: OWNER })).rejects.toThrow(/the seed diverges from the IR at the test stage/);
    expect(existsSync(join(s.root, ".sherpa/units/ios.yaml"))).toBe(false);
    s.contractFails.on = false;
    const seed = await api.handAdopt(s, "ios", UNIT, { rung: "seed", key: OWNER });
    expect(seed.events[0]).toMatchObject({ event: "adopted", evidence: { cold: "passed" } });
    expect(stateOf(s.root)).toBe("person");
    newGuide(s.root);
    s.contractFails.on = true;
    const before = text(s.root, `${GEN}/${UNIT}`);
    const result = await api.generateRun(s, "ios");
    expect(result.ok).toBe(true);
    // The IR won: the implementer wrote the unit again, in minimal-diff from the seed, and the person's line is gone.
    const call = s.provider.calls.filter((c) => c.label.startsWith("implement:notes.feature/useCase/createNote:ios")).at(-1)!;
    expect(String(call.messages[0]!.content)).toContain("previous file");
    expect(String(call.messages[0]!.content)).toContain(BY_HAND);
    expect(text(s.root, `${GEN}/${UNIT}`)).not.toBe(before);
    expect(text(s.root, `${GEN}/${UNIT}`)).not.toContain(BY_HAND);
    expect(stateOf(s.root)).toBe("current");
    const hand = handOf(s.root);
    expect(hand.files[UNIT]).toBeUndefined();
    expect(hand.retired[0].events.map((e: any) => e.event)).toEqual(["adopted", "stale", "superseded"]);
    expect(lockOf(s.root).files[UNIT].origin).toBeUndefined();
  });

  it("a region the model changed outside its changed element, on a seed, blocks and opens an escalation", async () => {
    const s = copy();
    editInside(s.root);
    await api.handAdopt(s, "ios", UNIT, { rung: "seed", key: OWNER });
    newGuide(s.root);
    s.contractFails.on = true;
    const result = await api.generateRun(s, "ios");
    expect(result.ok).toBe(false);
    const feature = result.irs.find((o) => o.ir === "notes.feature")!;
    expect(feature.status).toBe("needs-human");
    expect(feature.escalations).toEqual([{ unit: "notes.feature/useCase/createNote", path: UNIT, kind: "outside", default: "adapt" }]);
    expect(handOf(s.root).files[UNIT]).toMatchObject({ status: "escalated", escalation: { kind: "outside", options: ["accept", "adapt"] } });
    expect(rules(await api.gateRun(s, "G3", "notes.feature@ios"))).toContain("hand/escalation");
    // The seed lost to the IR: its bytes do not come back.
    await expect(api.handDecide(s, "ios", UNIT, "keep", OWNER)).rejects.toThrow(/not an option/);
  });

  it("over the cap of units per feature, G4 waits for an owner's signed decision", async () => {
    const s = copy();
    const config = join(s.root, ".sherpa/config.yaml");
    writeFileSync(config, readFileSync(config, "utf8").replace(/^limits:\n/m, "limits:\n  personUnits: 1\n"));
    const units = api.generatePlan(s.root, "ios").units.filter((u) => u["writer"] === "model" && String(u["unit"]).startsWith("notes.feature/")).map((u) => u["path"] as string);
    for (const path of units.slice(0, 2)) {
      editOutside(s.root, path);
      await api.handAdopt(s, "ios", path, { rung: "unit", reason: "model-capability", key: OWNER });
    }
    const gate = await api.gateRun(s, "G4", "notes.app");
    // The adopted code has no G3 verdict of a green light yet, so the pipeline fails; the cap is told beside it (0183).
    expect(gate.layers.map((l) => [l.name, l.status])).toEqual([["drift", "pass"], ["integrated", "pass"], ["parity", "pass"], ["pipeline", "fail"]]);
    expect(rules(gate)).toContain("hand/cap");
    expect(api.handCap(s.root, "ios", "notes.feature", OWNER, NOW())).toMatchObject({ kind: "hand-cap", ir: "notes.feature", count: 2, by: "sample-developer" });
    expect(rules(await api.gateRun(s, "G4", "notes.app"))).not.toContain("hand/cap");
    // Counted by rung and reason, in metrics and in status.
    expect((api.metrics(s.root).targets as any).ios.hand).toMatchObject({ seed: 0, unit: 2, byReason: { "model-capability": 2 }, escalations: 0 });
    expect((api.status(s.root).targets as any).ios.hand.unit).toBe(2);
  });

  it("the context of ir.revise holding the path of a seed is refused before the call", async () => {
    const s = copy();
    editOutside(s.root);
    await api.handAdopt(s, "ios", UNIT, { rung: "seed", key: OWNER });
    api.irBump(s.root, "notes.feature", "patch");
    const flag = { id: "g2.rule:TR-2:createNote", check: "TR-2", layer: "verifier" as const, element: "createNote", message: `The code at ${GEN}/${UNIT} saves before it checks the title.`, evidence: { kind: "quote" as const, quote: "createNote" }, blocks: true, verified: true };
    mergeFindings(s.root, "G2", "notes.feature", "sha256:seeded", settle([flag]), ["verifier"], 2, NOW());
    await expect(api.irRevise(s, "notes.feature")).rejects.toThrow(/hand\/context/);
    expect(s.provider.calls.some((c) => c.label.startsWith("ir.revise:"))).toBe(false);
  });
});

describe("code people write: renewal, regeneration and the ladder", () => {
  it("generating again at unchanged inputs makes no call and no diff, for a seed and for a unit", async () => {
    const s = copy();
    const [other] = api.generatePlan(s.root, "ios").units.filter((u) => u["writer"] === "model" && String(u["unit"]).startsWith("notes.feature/") && u["path"] !== UNIT).map((u) => u["path"] as string);
    editOutside(s.root);
    editOutside(s.root, other);
    await api.handAdopt(s, "ios", UNIT, { rung: "seed", key: OWNER });
    await api.handAdopt(s, "ios", other!, { rung: "unit", reason: "neutral", key: OWNER });
    const tree = snapshot(join(s.root, GEN));
    const calls = implementCalls(s);
    const result = await api.generateRun(s, "ios");
    expect(result.ok).toBe(true);
    expect(implementCalls(s)).toBe(calls);
    expect(snapshot(join(s.root, GEN))).toEqual(tree);
    expect(result.irs.find((o) => o.ir === "notes.feature")!.units.filter((u) => u.how === "person").map((u) => u.path).sort()).toEqual([UNIT, other].sort());
    // Another project that reuses this tree takes what models wrote, never the bytes a person keeps.
    const entries = Object.entries(lockOf(s.root).files as Record<string, { writer: string; input: string; origin?: string }>).filter(([, e]) => e.writer === "model" && e.input !== "stub");
    expect(entries.filter(([, e]) => e.origin === "person").map(([path]) => path).sort()).toEqual([UNIT, other].sort());
    expect(api.generateReuse(copy().root, join(s.root, GEN))).toEqual({ taken: entries.length - 2, skipped: [] });
  });

  it("a contract change that the person's code still passes renews its record by program: no model call, no escalation", async () => {
    const s = copy();
    editOutside(s.root);
    const adopted = await api.handAdopt(s, "ios", UNIT, { rung: "unit", reason: "pack-gap", key: OWNER });
    const bytes = text(s.root, `${GEN}/${UNIT}`);
    newGuide(s.root);
    const calls = implementCalls(s);
    const result = await api.generateRun(s, "ios");
    expect(result.ok).toBe(true);
    expect(implementCalls(s)).toBe(calls);
    expect(result.irs.flatMap((o) => o.units).find((u) => u.path === UNIT)!.how).toBe("renewed");
    expect(result.irs.every((o) => !o.escalations)).toBe(true);
    const record = handOf(s.root).files[UNIT];
    expect(record.key).not.toBe(adopted.key);
    expect(record.events.at(-1)).toMatchObject({ event: "renewed", evidence: { stage: "test" } });
    expect(record.signature).toBe(adopted.signature);
    expect(text(s.root, `${GEN}/${UNIT}`).split("\n").slice(1)).toEqual(bytes.split("\n").slice(1));
    expect(stateOf(s.root)).toBe("person");
  });

  it("tries the rungs in order and records each outcome: token, platform-only, backport", async () => {
    const at = { target: "ios", path: UNIT, at: NOW() };
    const taken = async (): Promise<RungAnswer> => ({ outcome: "taken" });
    const refused = async (): Promise<RungAnswer> => ({ outcome: "refused", why: "not that" });
    const never = async (): Promise<RungAnswer> => {
      throw new Error("a rung after the one taken was tried");
    };
    expect(await climb({ token: taken, backport: never, seed: never, unit: never }, at)).toMatchObject({ chosen: "token", tried: [{ rung: "token", outcome: "taken" }] });
    expect(await climb({ token: refused, "platform-only": refused, backport: taken, seed: never, unit: never }, at)).toMatchObject({ chosen: "backport", tried: [{ rung: "token" }, { rung: "platform-only" }, { rung: "backport", outcome: "taken" }] });
    // Platform-only before hooks exist: no backport, no seed, a unit with reason neutral.
    const platform = await climb({ "platform-only": taken, backport: never, seed: never, unit: taken }, at);
    expect(platform.tried.map((t) => [t.rung, t.outcome])).toEqual([["token", "unavailable"], ["platform-only", "refused"], ["backport", "skipped"], ["seed", "skipped"], ["unit", "taken"]]);
    expect(platform).toMatchObject({ chosen: "unit", reason: "neutral" });
  });

  it("tries the seed, and the unit when the IR does not suffice to write the code again cold; the ladder is recorded", async () => {
    const s = copy();
    editOutside(s.root);
    const seeded = await api.handClimb(s, "ios", UNIT, {}, { key: OWNER, reason: "model-capability" });
    expect(seeded.tried.map((t) => [t.rung, t.outcome])).toEqual([["token", "unavailable"], ["platform-only", "refused"], ["backport", "unavailable"], ["seed", "taken"]]);
    expect(handOf(s.root).files[UNIT].rung).toBe("seed");

    const t = copy();
    editOutside(t.root);
    // A cold generation outside the tree does not build: the IR does not suffice, so the seed is refused and the unit taken.
    const exec: Exec = async (program, args, options) => {
      const result = await t.exec!(program, args, options);
      return options.cwd.includes("sherpa-cold-") && t.tools.ran.at(-1) === "build" ? { code: 1, output: `${join(options.cwd, "Package.swift")}:1:1: error: does not build cold`, timedOut: false } : result;
    };
    const unit = await api.handClimb({ ...t, exec }, "ios", UNIT, {}, { key: OWNER, reason: "model-capability" });
    expect(unit.tried.map((r) => [r.rung, r.outcome])).toEqual([["token", "unavailable"], ["platform-only", "refused"], ["backport", "unavailable"], ["seed", "refused"], ["unit", "taken"]]);
    expect(unit.tried[3]!.why).toMatch(/cold generation/);
    expect(handOf(t.root).files[UNIT]).toMatchObject({ rung: "unit", reason: "model-capability" });
    const log = readFileSync(join(t.root, ".sherpa/units/ladder.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    expect(log.at(-1)).toMatchObject({ target: "ios", path: UNIT, chosen: "unit" });
  });
});
