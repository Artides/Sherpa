import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { logPath, readLog } from "../src/core/ir/operations.js";
import { IR, briefed, edit, freeze, handEdit, sampleCopy } from "./support/stand-in.js";

const DOMAIN = IR("notes.domain");
const rulesOfG2 = async (session: api.Session, id: string) => (await api.gateRun(session, "G2", id)).layers[0]!.diagnostics.map((d) => d.ruleId);

describe("the operation log: every draft is the end of a chain of recorded operations", () => {
  it("records what the writer returned and what the links set, and the replay gives the same bytes with no model", async () => {
    const session = await briefed();
    // Start from nothing: the writer writes every file of the brief.
    rmSync(join(session.root, ".sherpa/ir"), { recursive: true, force: true });
    const calls = session.provider.calls.length;
    const written = await api.irWrite(session, "notes");
    expect(written.ok).toBe(true);
    const log = readLog(session.root, DOMAIN);
    expect(log[0]).toMatchObject({ from: null, op: { kind: "write" }, role: "irWriter", run: "test" });
    expect(log.at(-1)!.to).toMatch(/^sha256:/);
    const replayed = api.irReplay(session.root);
    expect(replayed.ok).toBe(true);
    expect(replayed.files.map((f) => f.file).sort()).toEqual([".sherpa/ir/app.composition.yaml", ".sherpa/ir/note-store.port.yaml", ".sherpa/ir/notes.domain.yaml", ".sherpa/ir/notes.feature.yaml"]);
    // The replay is a program: it calls no model. (The writer made one call per kind of file, 0056.)
    expect(session.provider.calls.length).toBe(calls + 4);
    expect(await rulesOfG2(session, "notes.domain")).not.toContain("ir/hand-edited");
    // The links are a program operation, recorded by what they set.
    edit(session.root, IR("notes.feature"), (f) => delete f.requires[0].snapshot);
    api.irLink(session.root);
    expect(readLog(session.root, IR("notes.feature")).at(-1)!.op).toMatchObject({ kind: "set", by: "link", set: [{ path: ["requires", 0, "snapshot"] }] });
    expect(api.irReplay(session.root, "notes.feature")).toMatchObject({ ok: true, files: [{ operations: 3 }] });
  });

  it("a draft edited outside the engine fails G2 with ir/hand-edited, and the replay says where", async () => {
    const session = await briefed();
    handEdit(session.root, DOMAIN, (d) => (d.description = "Changed by hand."));
    expect(await rulesOfG2(session, "notes.domain")).toContain("ir/hand-edited");
    expect(api.irReplay(session.root, "notes.domain")).toMatchObject({ ok: false, files: [{ file: DOMAIN, problem: "the operations give other bytes than the file" }] });
    // Through the engine (here, a test standing in for an engine operation) the same change is a step of the chain.
    const root = sampleCopy();
    edit(root, DOMAIN, (d) => (d.description = "Changed by an operation."));
    expect(api.irReplay(root, "notes.domain").ok).toBe(true);
  });

  it("a log edited to match a hand edit is caught by the replay: the operation does not give the bytes it claims", async () => {
    const session = await briefed();
    handEdit(session.root, DOMAIN, (d) => (d.description = "Changed by hand."));
    // The last line now claims the bytes on disk, without an operation that gives them.
    const path = logPath(session.root, DOMAIN);
    const lines = readFileSync(path, "utf8").trim().split("\n").map((l) => JSON.parse(l));
    const { createHash } = await import("node:crypto");
    lines.at(-1).to = `sha256:${createHash("sha256").update(readFileSync(join(session.root, DOMAIN), "utf8")).digest("hex")}`;
    writeFileSync(path, `${lines.map((l: unknown) => JSON.stringify(l)).join("\n")}\n`);
    expect(await rulesOfG2(session, "notes.domain")).not.toContain("ir/hand-edited");
    const replayed = api.irReplay(session.root, "notes.domain");
    expect(replayed.ok).toBe(false);
    expect(replayed.files[0]!.problem).toMatch(/^operation 1 gives sha256:\w+, and the log says sha256:/);
    // The limit the decision states: a forged operation that does give the bytes (a whole-file write of them) is not caught.
    lines.at(-1).op = { kind: "write", text: readFileSync(join(session.root, DOMAIN), "utf8") };
    writeFileSync(path, `${lines.map((l: unknown) => JSON.stringify(l)).join("\n")}\n`);
    expect(api.irReplay(session.root, "notes.domain").ok).toBe(true);
  });

  it("a new version's chain starts at its frozen copy: freeze and bump are recorded, and the replay goes through them", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    const frozen = readLog(session.root, DOMAIN).at(-1)!;
    expect(frozen.op).toMatchObject({ kind: "set", by: "freeze" });
    // A frozen file is not among the drafts replayed; named, it replays the chain that ended in its freeze (0059 §20).
    expect(api.irReplay(session.root).files.map((f) => f.file)).not.toContain(DOMAIN);
    const chain = readLog(session.root, DOMAIN).length;
    expect(api.irReplay(session.root, "notes.domain")).toMatchObject({ ok: true, files: [{ operations: chain }] });
    api.irBump(session.root, "notes.domain", "minor");
    const bump = readLog(session.root, DOMAIN).at(-1)!;
    expect(bump).toMatchObject({ from: frozen.to, op: { kind: "set", by: "bump", remove: [["frozen"]] } });
    expect(api.irReplay(session.root, "notes.domain")).toMatchObject({ ok: true, files: [{ operations: 1 }] });
    edit(session.root, DOMAIN, (d) => (d.description = "The next version."));
    expect(api.irReplay(session.root, "notes.domain")).toMatchObject({ ok: true, files: [{ operations: 2 }] });
    expect(await rulesOfG2(session, "notes.domain")).not.toContain("ir/hand-edited");
  });

  it("a draft with no log at all is hand-edited", async () => {
    const session = await briefed();
    writeFileSync(logPath(session.root, DOMAIN), "");
    expect(await rulesOfG2(session, "notes.domain")).toContain("ir/hand-edited");
    expect(api.irReplay(session.root, "notes.domain").files[0]!.problem).toBe("no operation is recorded for this file");
  });
});
