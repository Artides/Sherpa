import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { NOW, briefed, dataOf, sampleCopy, sampleIrFiles, standIn, type Override } from "./support/stand-in.js";

function broken(): { name: string; yaml: string }[] {
  return sampleIrFiles().map((file) => {
    if (file.name !== "notes.domain.yaml") return file;
    const data = parse(file.yaml);
    data.stateMachines[0].ignored = [];
    return { name: file.name, yaml: stringify(data, { lineWidth: 0 }) };
  });
}

const answering = (...attempts: { name: string; yaml: string }[][]): Override => (call) => {
  if (!call.label.startsWith("ir.write:")) return undefined;
  const files = attempts[Number(call.label.split(":").at(-1)) - 1];
  return files ? { label: call.label, output: { files } } : undefined;
};

async function ready(override: Override) {
  const session = await briefed(override);
  const { rmSync } = await import("node:fs");
  rmSync(join(session.root, ".sherpa", "ir"), { recursive: true });
  return session;
}

describe("the IR writer", () => {
  it("writes only from a brief that passed G1", async () => {
    const root = sampleCopy();
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    await expect(api.irWrite(session, "notes")).rejects.toThrow(/has not passed G1/);
    expect(session.provider.calls.some((c) => c.label.startsWith("ir.write"))).toBe(false);
  });

  it("works in a fresh context: the brief, the decision log, the spec-side rules and the schemas, never the interview", async () => {
    const session = await ready(answering(sampleIrFiles()));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 1, diagnostics: [] });
    const call = session.provider.calls.find((c) => c.label === "ir.write:notes:1")!;
    expect(call.model).toBe("claude-opus-5-5");
    const sources = dataOf(call).map((d) => d.source);
    expect(sources).toEqual(["schemas/ir/common.schema.json", "schemas/ir/domain.schema.json", "schemas/ir/feature.schema.json", "schemas/ir/port.schema.json", "schemas/ir/composition.schema.json", "profile motion 0.1.0", "rules", ".sherpa/briefs/notes.brief.yaml", ".sherpa/decisions/notes.yaml"]);
    const prompt = JSON.stringify([call.system, call.messages]);
    expect(prompt).not.toContain("We already have native storage code");
    expect(prompt).toContain("TR-1 (mandatory)");
    expect(prompt).not.toContain("TR-3");
    expect(call.system.every((part) => part.cache)).toBe(true);
  });

  it("gets back what the deterministic checks refuse, and corrects it", async () => {
    const session = await ready(answering(broken(), sampleIrFiles()));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 2 });
    const second = session.provider.calls.find((c) => c.label === "ir.write:notes:2")!;
    const feedback = dataOf(second).find((d) => d.source === "checks")!.text;
    expect(feedback).toMatch(/\.sherpa\/ir\/notes\.domain\.yaml:\d+ machine\/total: /);
    expect(api.irCheck(session.root).diagnostics).toEqual([]);
  });

  it("stops after the attempts the configuration allows, and says what is still wrong", async () => {
    const session = await ready(answering(broken(), broken(), broken(), sampleIrFiles()));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: false, attempts: 3 });
    expect(result.diagnostics.map((d) => d.ruleId)).toContain("machine/total");
    expect(session.provider.calls.filter((c) => c.label.startsWith("ir.write")).length).toBe(3);
  });

  it("writes only IR files under .sherpa/ir, whatever the model returns", async () => {
    const elsewhere = [{ name: "../config.yaml", yaml: "sherpa: hacked\n" }, { name: "rules/extra.yaml", yaml: "rules: []\n" }, { name: "notes.txt", yaml: "x\n" }];
    const session = await ready(answering(elsewhere, elsewhere, elsewhere));
    const config = readFileSync(join(session.root, ".sherpa", "config.yaml"), "utf8");
    const result = await api.irWrite(session, "notes");
    expect(result.ok).toBe(false);
    expect([...new Set(result.diagnostics.map((d) => d.ruleId))]).toEqual(["writer/path"]);
    expect(readFileSync(join(session.root, ".sherpa", "config.yaml"), "utf8")).toBe(config);
    expect(existsSync(join(session.root, ".sherpa", "rules", "extra.yaml"))).toBe(false);
    expect(existsSync(join(session.root, ".sherpa", "ir", "notes.txt"))).toBe(false);
  });

  it("never lets a model write a snapshot: the engine copies it from the provider", async () => {
    const forged = sampleIrFiles().map((file) => (file.name === "notes.feature.yaml" ? { name: file.name, yaml: file.yaml.replace(/hash: sha256:[0-9a-f]{64}/g, `hash: sha256:${"f".repeat(64)}`) } : file));
    const session = await ready(answering(forged));
    const result = await api.irWrite(session, "notes");
    expect(result.ok).toBe(true);
    expect(readFileSync(join(session.root, ".sherpa", "ir", "notes.feature.yaml"), "utf8")).not.toContain("f".repeat(64));
  });
});

describe("the interview", () => {
  it("stops at a question with no answer and continues from the transcript on disk", async () => {
    const root = sampleCopy();
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));
    const first = await api.interviewRun(session, "notes", { request: fixture.request!, answers: fixture.answers!.slice(0, 3) });
    expect(first).toEqual({ turns: 8, question: "Where are notes kept, and who owns the code that keeps them?" });
    expect(existsSync(join(root, ".sherpa", "briefs", "notes.brief.yaml"))).toBe(false);
    const second = await api.interviewRun({ ...session, provider: standIn(root) }, "notes", { answers: fixture.answers!.slice(3) });
    expect(second).toMatchObject({ turns: 17, brief: ".sherpa/briefs/notes.brief.yaml", diagnostics: [] });
    const transcript = parse(readFileSync(join(root, ".sherpa", "briefs", "notes.interview.yaml"), "utf8"));
    expect(transcript.turns.map((t: any) => t.by).join(" ")).toBe("developer " + "interviewer developer ".repeat(8).trim());
  });

  it("needs what the developer asks for to begin, and refuses answers nobody asked for", async () => {
    const root = sampleCopy();
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    await expect(api.interviewRun(session, "notes", {})).rejects.toThrow(/starts from what the developer asks for/);
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));
    await expect(api.interviewRun(session, "notes", { request: fixture.request!, answers: [...fixture.answers!, "And one more thing."] })).rejects.toThrow(/1 answer\(s\) unused/);
  });

  it("sends a brief the checks refuse back to its writer", async () => {
    const root = sampleCopy();
    const { BRIEF } = await import("./support/notes.js");
    const bad = { ...BRIEF, expectedResult: BRIEF.expectedResult.map((r, i) => (i === 0 ? { ...r, turns: [40] } : r)) };
    const provider = standIn(root, (call) => (call.label === "interview.brief:notes:1" ? { label: call.label, output: bad } : undefined));
    const result = await api.interviewRun({ root, provider, runId: "test", now: NOW }, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    expect(result.diagnostics).toEqual([]);
    const second = provider.calls.find((c) => c.label === "interview.brief:notes:2")!;
    expect(dataOf(second).find((d) => d.source === "checks")!.text).toBe("brief/turn: the interview has no turn 40");
  });

  it("writes the brief with what it has once the question limit is reached", async () => {
    const root = sampleCopy();
    const { edit } = await import("./support/stand-in.js");
    edit(root, ".sherpa/config.yaml", (c) => (c.limits.interviewQuestions = 2));
    const provider = standIn(root);
    const fixture = api.interviewFixture(join(root, "fixtures", "interview.yaml"));
    const result = await api.interviewRun({ root, provider, runId: "test", now: NOW }, "notes", { request: fixture.request!, answers: fixture.answers!.slice(0, 2) });
    expect(result.turns).toBe(5);
    expect(provider.calls.filter((c) => c.label.startsWith("interview.turn")).length).toBe(2);
    expect(result.diagnostics!.map((d) => d.ruleId)).toContain("brief/turn");
  });
});
