import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { stringify } from "yaml";
import { counterexampleOf, mutantsOf, mutationReport } from "../src/core/interpreter/mutate.js";
import { behaviorPacket, renderPacket } from "../src/core/packets/behavior.js";
import { lintPacket } from "../src/core/packets/lint.js";
import { Words } from "../src/core/packets/words.js";
import { Workspace } from "../src/core/workspace.js";
import { sampleCopy } from "./support/stand-in.js";

const feature = (root: string) => {
  const ws = Workspace.load(root);
  return { ws, file: ws.file("notes.feature")! };
};

function declare(root: string, version: string, equivalent: { mutant: string; reason: string }[]): void {
  mkdirSync(join(root, ".sherpa/mutants"), { recursive: true });
  writeFileSync(join(root, ".sherpa/mutants/notes.feature.yaml"), stringify({ ir: "notes.feature", version, equivalent: equivalent.map((e) => ({ ...e, by: "sample-developer" })) }));
}

describe("mutants of the visible and enabled conditions and of the errors of use-case steps", () => {
  it("changes every visibleWhen, and every error a step gives when the use case has another", () => {
    const { file } = feature(sampleCopy());
    const ids = mutantsOf(file).map((m) => m.id);
    expect(ids).toContain("negateVisible:NoteList.busy");
    expect(ids).toContain("dropVisible:NoteList.busy");
    expect(ids).toContain("swapError:createNote.validateDraft");
    expect(ids).toContain("swapError:createNote.storeIt.Unavailable");
  });

  it("lists the enabledWhen changes as unobservable and leaves them out of the score: no record shows a node enabled", () => {
    const { ws, file } = feature(sampleCopy());
    const enabled = mutantsOf(file).filter((m) => m.id.startsWith("negateEnabled:"));
    expect(enabled.length).toBeGreaterThan(0);
    expect(enabled.every((m) => m.observable === false)).toBe(true);
    const report = mutationReport(ws, file);
    expect(report.unobservable.map((m) => m.id).sort()).toEqual(enabled.map((m) => m.id).sort());
    expect(report.total).toBe(mutantsOf(file).length - enabled.length);
  });
});

describe("equivalent mutants: declared with a reason, checked by program on the walks", () => {
  it("keeps in the score a mutant declared equivalent for which a walk gives a counterexample", () => {
    const root = sampleCopy();
    const { ws, file } = feature(root);
    const before = mutationReport(ws, file);
    const refuted = before.survivors.find((m) => counterexampleOf(ws, file, m.id) !== undefined);
    expect(refuted, "a survivor of the written scenarios that a walk notices").toBeDefined();
    declare(root, file.version, [{ mutant: refuted!.id, reason: "Nobody can see the difference." }]);
    const after = mutationReport(Workspace.load(root), Workspace.load(root).file("notes.feature")!);
    expect(after.score).toBe(before.score);
    expect(after.survivors.find((m) => m.id === refuted!.id)).toMatchObject({ counterexample: expect.stringMatching(/^walk\d+/) });
    expect(after.equivalent).toEqual([]);
  });

  it("leaves out of the score a declared mutant no walk refutes, with its reason, and ignores a declaration of another version", () => {
    const root = sampleCopy();
    const { ws, file } = feature(root);
    const before = mutationReport(ws, file);
    const held = before.survivors.find((m) => counterexampleOf(ws, file, m.id) === undefined);
    expect(held).toBeDefined();
    declare(root, "9.9.9", [{ mutant: held!.id, reason: "Closing the editor leads nowhere a person can see." }]);
    expect(mutationReport(Workspace.load(root), Workspace.load(root).file("notes.feature")!).score).toBe(before.score);
    declare(root, file.version, [{ mutant: held!.id, reason: "Closing the editor leads nowhere a person can see." }]);
    const after = mutationReport(Workspace.load(root), Workspace.load(root).file("notes.feature")!);
    expect(after.equivalent).toEqual([{ id: held!.id, change: held!.change, reason: "Closing the editor leads nowhere a person can see.", by: "sample-developer" }]);
    expect(after.survivors.map((m) => m.id)).not.toContain(held!.id);
    expect(after.score).toBeCloseTo(before.caught / (before.total - before.invalid - 1), 6);
    // The behavior packet says it in a sentence a person reads, and the lint finds nothing of the IR in it.
    const ws2 = Workspace.load(root);
    const file2 = ws2.file("notes.feature")!;
    const packet = behaviorPacket(ws2, file2, { assumptions: [], findings: [], highRisk: false, mutation: after });
    expect(packet.mutants!.equivalent).toEqual([expect.stringMatching(/nothing anyone could see would change: so declared, and no random walk shows otherwise\.$/)]);
    expect(packet.references["equivalent"]).toEqual([{ mutant: held!.id, reason: "Closing the editor leads nowhere a person can see.", by: "sample-developer" }]);
    expect(lintPacket(renderPacket(packet), new Words(ws2, file2).ids)).toEqual([]);
  });
});
