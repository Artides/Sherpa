import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { readLog } from "../src/core/ir/operations.js";
import { NOW, briefed, dataOf, sampleCopy, sampleIrFiles, standIn, type Override } from "./support/stand-in.js";

function broken(): { name: string; yaml: string }[] {
  return sampleIrFiles().map((file) => {
    if (file.name !== "notes.domain.yaml") return file;
    const data = parse(file.yaml);
    data.stateMachines[0].ignored = [];
    return { name: file.name, yaml: stringify(data, { lineWidth: 0 }) };
  });
}

/** The writer is asked for one kind of file at a time (0056): each attempt answers with the files of the kind asked. */
const ofKind = (files: { name: string; yaml: string }[], kind: string) => files.filter((f) => (CATALOG.test(f.name) ? kind === "feature" : !/\.(domain|port|feature|composition)\.yaml$/.test(f.name) || f.name.endsWith(`.${kind}.yaml`)));
const CATALOG = /^strings\//;
const answering = (...attempts: { name: string; yaml: string }[][]): Override => (call) => {
  if (!call.label.startsWith("ir.write:")) return undefined;
  const [, , kind, attempt] = call.label.split(":");
  const files = attempts[Number(attempt) - 1];
  return files ? { label: call.label, output: { files: ofKind(files, kind!) } } : undefined;
};
/** The reviser's repair of the broken domain, from the writer's second attempt. */
const IGNORED = "[{states: [draft], events: [archive], rationale: \"A draft was never stored, so there is nothing to archive.\"}]";
const repairing = (fix: boolean): Override => (call) =>
  call.label.startsWith("ir.write.repair:")
    ? { label: call.label, output: { answers: [], operations: fix ? [{ file: ".sherpa/ir/notes.domain.yaml", op: "replace", at: "stateMachines/NoteLifecycle/ignored", yaml: IGNORED }] : [] } }
    : undefined;
const both = (...overrides: Override[]): Override => (call) => overrides.map((o) => o(call)).find(Boolean);

async function ready(override: Override) {
  const session = await briefed(override);
  const { rmSync } = await import("node:fs");
  rmSync(join(session.root, ".sherpa", "ir"), { recursive: true });
  return session;
}

describe("the IR writer", () => {
  it("writes the catalog of texts beside the IR, and an asset it binds without a hash gets one from the engine", async () => {
    // As a model returns them: the feature binds the catalog and, as it is told, writes no hash; the catalog has a text more.
    const files = sampleIrFiles().map((file) => {
      if (file.name !== "notes.feature.yaml") return file;
      const data = parse(file.yaml);
      for (const asset of data.assets) delete asset.hash;
      return { name: file.name, yaml: stringify(data, { lineWidth: 0 }) };
    });
    const catalog = readFileSync(join(sampleCopy(), ".sherpa", "strings", "notes.csv"), "utf8") + "unused,Unused,Inutilizzato\n";
    const session = await ready(answering([...files, { name: "strings/notes.csv", yaml: catalog }]));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 1 });
    expect(result.files.sort()).toEqual(sampleIrFiles().map((f) => `.sherpa/ir/${f.name}`).sort());
    expect(readFileSync(join(session.root, ".sherpa", "strings", "notes.csv"), "utf8")).toBe(catalog);
    const feature = parse(readFileSync(join(session.root, ".sherpa", "ir", "notes.feature.yaml"), "utf8"));
    expect(feature.assets.every((a: any) => /^sha256:[0-9a-f]{64}$/.test(a.hash))).toBe(true);
    // Anything else outside .sherpa/ir is refused.
    const other = await ready(answering([...files, { name: "strings/../config.yaml", yaml: "x: 1" }], files));
    expect((await api.irWrite(other, "notes")).attempts).toBe(2);
  });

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
    const call = session.provider.calls.find((c) => c.label === "ir.write:notes:domain:1")!;
    expect(call.model).toBe("claude-opus-5-5");
    const sources = dataOf(call).map((d) => d.source);
    expect(sources).toEqual(["schemas/ir/common.schema.json", "schemas/ir/domain.schema.json", "schemas/ir/feature.schema.json", "schemas/ir/port.schema.json", "schemas/ir/composition.schema.json", "profile motion 0.1.0", "rules", ".sherpa/briefs/notes.brief.yaml", ".sherpa/decisions/notes.yaml", ".sherpa/strings/notes.csv", ".sherpa/tokens/motion.tokens.json"]);
    const prompt = JSON.stringify([call.system, call.messages]);
    expect(prompt).not.toContain("We already have native storage code");
    expect(prompt).toContain("TR-1 (mandatory)");
    // The rules of the code side are not the writer's: TR-3 is one. (The decision log may name it, where a person decided a finding on it.)
    expect(dataOf(call).find((d) => d.source === "rules")!.text).not.toContain("TR-3");
    expect(call.system.every((part) => part.cache)).toBe(true);
    // One kind at a time, in the order files freeze; each call sees the files written before it.
    expect(session.provider.calls.filter((c) => c.label.startsWith("ir.write")).map((c) => c.label)).toEqual(["ir.write:notes:domain:1", "ir.write:notes:port:1", "ir.write:notes:feature:1", "ir.write:notes:composition:1"]);
    const feature = session.provider.calls.find((c) => c.label === "ir.write:notes:feature:1")!;
    expect(dataOf(feature).map((d) => d.source)).toEqual(expect.arrayContaining([".sherpa/ir/notes.domain.yaml", ".sherpa/ir/note-store.port.yaml"]));
    expect(dataOf(feature).map((d) => d.source)).not.toContain(".sherpa/ir/notes.app.composition.yaml");
  });

  it("refuses a file of another kind than the one asked", async () => {
    const session = await ready((call) => (call.label === "ir.write:notes:domain:1" ? { label: call.label, output: { files: sampleIrFiles() } } : answering(sampleIrFiles(), sampleIrFiles())(call)));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 2 });
    const second = session.provider.calls.find((c) => c.label === "ir.write:notes:domain:2")!;
    expect(dataOf(second).find((d) => d.source === "checks")!.text).toContain("writer/kind");
  });

  it("repairs what the deterministic checks refuse with the reviser's operations, never by writing the file again", async () => {
    const session = await ready(both(answering(broken(), sampleIrFiles()), repairing(true)));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 2 });
    expect(session.provider.calls.some((c) => c.label === "ir.write:notes:domain:2")).toBe(false);
    const repair = session.provider.calls.find((c) => c.label === "ir.write.repair:notes:notes.domain:2")!;
    expect(repair.model).toBe("claude-opus-5-5");
    expect(dataOf(repair).find((d) => d.source === "findings")!.text).toMatch(/check: machine\/total/);
    expect(readLog(session.root, ".sherpa/ir/notes.domain.yaml").map((l) => l.role)).toEqual(["irWriter", "irReviser"]);
    expect(api.irReplay(session.root, "notes.domain").ok).toBe(true);
    expect(api.irCheck(session.root).diagnostics.filter((d) => d.ruleId !== "scenario/coverage")).toEqual([]);
  });

  it("asks the writer again, not the reviser, when two files share an ID", async () => {
    const clash = sampleIrFiles().map((f) => (f.name === "notes.feature.yaml" ? { name: f.name, yaml: f.yaml.replace(/^id: notes\.feature$/m, "id: notes.domain") } : f));
    const session = await ready(answering(clash, sampleIrFiles()));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true });
    const labels = session.provider.calls.map((c) => c.label).filter((l) => l.startsWith("ir.write"));
    expect(labels).toContain("ir.write:notes:feature:2");
    expect(labels.some((l) => l.startsWith("ir.write.repair:"))).toBe(false);
  });

  it("asks the writer again, not the reviser, for a file its schema refuses, which no operation can reach (0107)", async () => {
    // The writer of a real G0 run named an assumption A-1, as the brief does; an IR ID has no hyphen.
    const refused = sampleIrFiles().map((f) => (f.name === "note-store.port.yaml" ? { name: f.name, yaml: `${f.yaml.trimEnd()}\nassumptions:\n  - {id: A-1, statement: The module paths are assumed., origin: {type: assumption, ref: brief}}\n` } : f));
    expect(refused.some((f) => f.yaml.includes("A-1"))).toBe(true);
    const session = await ready(answering(refused, sampleIrFiles()));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: true, attempts: 2 });
    const labels = session.provider.calls.map((c) => c.label).filter((l) => l.startsWith("ir.write"));
    expect(labels).toContain("ir.write:notes:port:2");
    expect(labels.some((l) => l.startsWith("ir.write.repair:"))).toBe(false);
    expect(dataOf(session.provider.calls.find((c) => c.label === "ir.write:notes:port:2")!).map((d) => d.text).join("\n")).toMatch(/schema\/pattern/);
  });

  it("stops after the attempts the configuration allows, and says what is still wrong", async () => {
    const session = await ready(both(answering(broken()), repairing(false)));
    const result = await api.irWrite(session, "notes");
    expect(result).toMatchObject({ ok: false, attempts: 3 });
    expect(result.diagnostics.map((d) => d.ruleId)).toContain("machine/total");
    expect(session.provider.calls.map((c) => c.label).filter((l) => l.startsWith("ir.write"))).toEqual(["ir.write:notes:domain:1", "ir.write.repair:notes:notes.domain:2", "ir.write.repair:notes:notes.domain:3"]);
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
