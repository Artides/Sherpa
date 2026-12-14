import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import * as api from "../src/core/api.js";
import { ROLE_PROMPTS, acceptEval, blockedRoles, changedSince, fingerprint, loadCases, roleFingerprint } from "../src/core/eval/run.js";
import { registerProvider } from "../src/core/model/providers.js";
import { RunStop, type Provider, type ProviderCall } from "../src/core/model/types.js";
import { judgesOf, policyVerdict, type PolicyInputs } from "../src/core/policy.js";
import { ENGINE_ROOT } from "../src/core/ir/validate.js";
import { frozenSample } from "./support/code-side.js";
import { REPO, sampleCopy } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

/** A provider the configuration names, standing in for a real one: it answers every call with an empty object. */
const made: ProviderCall[] = [];
const fake: Provider = {
  id: "g0-test",
  capabilities: { structuredOutput: true, tools: true, promptCaching: false },
  call: async (call) => {
    made.push(call);
    return { model: call.model, blocks: [{ type: "text", text: "{}" }], stop: "end", usage: { input: 1, output: 1, cacheRead: 0, cacheWrite: 0 } };
  },
};
registerProvider("g0-test", () => fake);

const CONFIG = ".sherpa/config.yaml";
const setConfig = (root: string, change: (text: string) => string) => writeFileSync(join(root, CONFIG), change(readFileSync(join(root, CONFIG), "utf8")));

/** A copy of the sample whose G0 baseline, signed by its owner, measured it as it is now: every case at its floors. */
function measured(): string {
  const root = sampleCopy();
  setConfig(root, (t) => t.replace("provider: claude-code", "provider: g0-test"));
  const config = parse(readFileSync(join(root, CONFIG), "utf8"));
  const cases = loadCases(root).map((c) => ({ id: c["id"], kind: c["kind"], metrics: c["expect"] ?? {}, costUsd: 0 }));
  const result = { status: "pass", partial: false, fingerprint: fingerprint(root), roles: roleFingerprint(root), models: Object.fromEntries(Object.entries(config.roles).map(([role, r]: [string, any]) => [role, r.model])), summary: {}, cases };
  acceptEval(root, result, OWNER, new Date("2026-12-12T10:00:00.000Z"));
  return root;
}

const call = (role: string) => ({ role: role as never, label: `g0-test:${role}`, system: [{ text: "Answer with an empty object." }], messages: [{ role: "user" as const, content: "Nothing." }] });

describe("D3: what influences the output is in G0's fingerprint, role by role", () => {
  it("gives every prompt of the engine to a role: no prompt escapes G0's groups", () => {
    const claimed = new Set(Object.values(ROLE_PROMPTS).flat());
    const files = readdirSync(join(ENGINE_ROOT, "prompts")).filter((n) => n.endsWith(".md")).map((n) => n.slice(0, -3));
    expect(files.filter((f) => !claimed.has(f))).toEqual([]);
  });

  it("changing a role's effort makes changedSince name that role's group, and only that role is blocked", () => {
    const root = measured();
    expect(changedSince(root)).toEqual([]);
    expect(blockedRoles(root)).toEqual({});
    setConfig(root, (t) => t.replace("verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low}", "verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: medium}"));
    expect(changedSince(root)).toEqual(["models", "role:verifier"]);
    expect(blockedRoles(root)).toEqual({ verifier: ["role:verifier"] });
  });

  it("changing the provider changes the group of every role that uses it", () => {
    const root = measured();
    setConfig(root, (t) => t.replace("provider: g0-test", "provider: anthropic"));
    expect(Object.keys(blockedRoles(root)).sort()).toEqual(Object.keys(roleFingerprint(root)).sort());
  });

  it("a shared group binds the roles that read it: a new pack guide blocks the implementers, the verifier and the probe, not the writer", () => {
    const root = measured();
    mkdirSync(join(root, ".sherpa/packs/ios/skills"), { recursive: true });
    writeFileSync(join(root, ".sherpa/packs/ios/skills/implementer.md"), "One more line of guidance.\n");
    expect(Object.keys(blockedRoles(root)).sort()).toEqual(["escalationImplementer", "implementer", "implementerProxy", "verifier"]);
  });

  it("a role's sampling is in its group: samples changes the verifier's fingerprint, unset it changes nothing (S0-05)", () => {
    const root = measured();
    const before = roleFingerprint(root);
    const models = fingerprint(root)["models"];
    setConfig(root, (t) => t.replace("verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low}", "verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low, samples: 3, aggregate: majority}"));
    expect(roleFingerprint(root)["verifier"]).not.toBe(before["verifier"]);
    expect(roleFingerprint(root)["implementer"]).toBe(before["implementer"]);
    expect(fingerprint(root)["models"]).not.toBe(models);
    expect(blockedRoles(root)).toEqual({ verifier: ["role:verifier"] });
  });

  it("a project profile is in the profiles group: changing one blocks every role (S0-19, OD-19)", () => {
    const root = measured();
    const profiles = fingerprint(root)["profiles"];
    mkdirSync(join(root, ".sherpa/profiles/motion"), { recursive: true });
    writeFileSync(join(root, ".sherpa/profiles/motion/0.1.0.yaml"), "a: project profile\n");
    expect(fingerprint(root)["profiles"]).not.toBe(profiles);
    expect(Object.keys(blockedRoles(root)).sort()).toEqual(Object.keys(roleFingerprint(root)).sort());
  });

  it("a baseline made before the role groups blocks every role on a change of prompts, models or cases", () => {
    const root = sampleCopy();
    // The sample's own baseline (2026-12-11) has no role groups and predates the prompts of M7.
    expect(parse(readFileSync(join(root, ".sherpa/evals/baseline.yaml"), "utf8")).roles).toBeUndefined();
    const blocked = blockedRoles(root);
    expect(Object.keys(blocked).sort()).toEqual(Object.keys(roleFingerprint(root)).sort());
    expect(blocked["verifier"]).toContain("prompts");
  });
});

describe("G0 by group: a real run does not call a role whose group changed", () => {
  it("refuses the call of the blocked role before any model, and makes the call of another role", async () => {
    const root = measured();
    setConfig(root, (t) => t.replace("verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low}", "verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: medium}"));
    const ctx = await api.contextOf({ root, runId: "g0" });
    const before = made.length;
    const refused = await ctx.runner!.call(call("verifier")).catch((e) => e);
    expect(refused).toBeInstanceOf(RunStop);
    expect((refused as RunStop).code).toBe("g0-blocked");
    expect((refused as RunStop).message).toMatch(/G0 has not measured the role verifier as it is now: role:verifier changed/);
    expect(made.length).toBe(before);
    await ctx.runner!.call(call("irWriter"));
    expect(made.length).toBe(before + 1);
    // The run log says why the call was not made.
    const log = readFileSync(join(root, ".sherpa/runs/g0.jsonl"), "utf8");
    expect(log).toMatch(/"reason":"g0-blocked"/);
  });

  it("does not bind a provider a test or a recording gives", async () => {
    const root = measured();
    setConfig(root, (t) => t.replace("effort: low}", "effort: medium}"));
    const ctx = await api.contextOf({ root, runId: "g0", provider: fake });
    await expect(ctx.runner!.call(call("verifier"))).resolves.toBeDefined();
  });
});

describe("P7 reads the judge's own group", () => {
  const sound = (judges: PolicyInputs["judges"]): PolicyInputs => ({ ir: "notes.feature", version: "0.2.0", kind: "feature", layer1: [], chain: null, scenarios: null, mutation: null, threshold: 0.8, uncovered: [], newAssumptions: [], downgraded: [], openBlocking: [], exceptions: [], newVariances: [], judges, exhausted: [] });

  it("a changed group of a judge makes P7 fail and the policy refuse; the other judges stay measured", () => {
    const root = measured();
    expect(judgesOf(root, ["verifier", "implementerProxy"]).map((j) => j.state)).toEqual(["over", "over"]);
    setConfig(root, (t) => t.replace("verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low}", "verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: medium}"));
    const judges = judgesOf(root, ["verifier", "implementerProxy"]);
    expect(judges.map((j) => j.state)).toEqual(["drifted", "over"]);
    expect(judges[0]!.evidence).toMatch(/G0 has not seen the role:verifier in use/);
    const verdict = policyVerdict(sound(judges), { approval: null, at: "2026-12-12T10:00:00.000Z" });
    expect(verdict.verdict).toBe("refuse");
    expect(verdict.conditions.filter((c) => c.holds === "fails").map((c) => c.id)).toEqual(["P7"]);
  });
});

describe("D3: the lock's provenance", () => {
  it("records effort, provider and the call that wrote each model unit, in no hash: a new effort leaves every unit current", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    const lock = JSON.parse(readFileSync(join(session.root, "generated/ios/sherpa.lock.json"), "utf8"));
    const unit = lock.files["Sources/NotesFeature/CreateNote.swift"];
    expect(unit).toMatchObject({ model: "claude-haiku-5-5", effort: "medium", provider: "recorded", promptHash: expect.stringMatching(/^sha256:/) });
    const call = session.provider.calls.find((c) => c.label.startsWith("implement:notes.feature/useCase/createNote:ios"))!;
    expect(call).toBeDefined();
    const before = api.generatePlan(session.root, "ios").units.map((u: any) => u.state);
    setConfig(session.root, (t) => t.replace("implementer: {model: claude-haiku-5-5, maxTokens: 16000, effort: medium}", "implementer: {model: claude-haiku-5-5, maxTokens: 16000, effort: high}"));
    expect(api.generatePlan(session.root, "ios").units.map((u: any) => u.state)).toEqual(before);
    expect(before.every((s: string) => s === "current")).toBe(true);
    expect(api.driftCheck(session.root, "ios").ok).toBe(true);
  });
});

void REPO;
