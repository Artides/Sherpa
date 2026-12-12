import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { loadApprovers, rolesFor, signApprovers } from "../src/core/approvers.js";
import { acceptedModels } from "../src/core/eval/run.js";
import { loadApprovals } from "../src/core/gates/approvals.js";
import { PEOPLE, OWNER, REVIEWER, STRANGER, approveAs, proposal, rootHash, signedProject } from "./support/signers.js";
import { NOW, briefed, sampleCopy, standIn } from "./support/stand-in.js";

const G1_RECORD = (root: string) => join(root, ".sherpa/approvals", `${loadApprovals(root).find((a) => a.gate === "G1")!.id}.yaml`);
const VERSION = (root: string, n: number) => join(root, ".sherpa/approvers", `${String(n).padStart(4, "0")}.yaml`);

describe("the approvers file: a chain of versions, each signed by an owner of the one before", () => {
  it("nobody approves without one, nor while its first version is not a root trusted outside the repository", () => {
    const root = sampleCopy({ unsigned: true });
    expect(loadApprovers(root).problems).toEqual(["there is no approvers file: .sherpa/approvers/0001.yaml"]);
    api.approversSign(root, proposal(), OWNER);
    const before = process.env["SHERPA_TRUSTED_ROOTS"];
    expect(api.approversList(root)).toMatchObject({ ok: false, versions: 1, people: [{ id: "sample-developer" }, { id: "android-reviewer" }] });
    expect(api.approversList(root).problems[0]).toMatch(/is not a root you trust/);
    expect(api.approversTrust(root).root).toBe(rootHash(root));
    expect(api.approversList(root)).toMatchObject({ ok: true, problems: [] });
    expect(process.env["SHERPA_TRUSTED_ROOTS"]).toBe(before);
  });

  it("the first version is signed by an owner it lists; the next by an owner of the one before, and an edit breaks the chain", () => {
    const root = sampleCopy({ unsigned: true });
    expect(() => signApprovers(root, PEOPLE, REVIEWER)).toThrow(/signed by an owner it lists/);
    expect(() => signApprovers(root, PEOPLE, STRANGER)).toThrow(/signed by an owner it lists/);
    signedProject(root);
    // The reviewer cannot make themself an owner.
    const promoted = PEOPLE.map((p) => (p.id === "android-reviewer" ? { ...p, roles: ["owner" as const] } : p));
    expect(() => signApprovers(root, promoted, REVIEWER)).toThrow(/only an owner of the current approvers file/);
    expect(signApprovers(root, promoted, OWNER).version).toBe(2);
    expect(loadApprovers(root).people.find((p) => p.id === "android-reviewer")!.roles).toEqual(["owner"]);
    // Now the reviewer is an owner and can sign version 3.
    expect(signApprovers(root, PEOPLE, REVIEWER).version).toBe(3);
    expect(loadApprovers(root).problems).toEqual([]);

    // Version 2 edited by hand: the chain no longer holds, and nobody may approve.
    const text = readFileSync(VERSION(root, 2), "utf8");
    writeFileSync(VERSION(root, 2), text.replace("- owner", "- platform-expert:ios"));
    const broken = loadApprovers(root);
    expect(broken.people).toEqual([]);
    expect(broken.problems).toEqual(expect.arrayContaining([".sherpa/approvers/0002.yaml: the signature of sample-developer does not hold", ".sherpa/approvers/0003.yaml does not follow the version before it"]));
    writeFileSync(VERSION(root, 2), text);
    // A version taken out leaves a hole.
    rmSync(VERSION(root, 2));
    expect(loadApprovers(root).problems).toEqual([".sherpa/approvers/0003.yaml is not version 2 of the chain"]);
  });

  it("knows the roles of each gate", () => {
    expect(rolesFor("G1", "notes")).toEqual(["owner"]);
    expect(rolesFor("G2", "notes.domain")).toEqual(["owner"]);
    expect(rolesFor("G2", "notes.note-store", "notes.note-store")).toEqual(["owner", "port-owner:notes.note-store"]);
    expect(rolesFor("G3", "notes.domain@android")).toEqual(["owner", "platform-expert:android"]);
    expect(rolesFor("G3", "notes.note-store@ios", "notes.note-store")).toEqual(["owner", "platform-expert:ios", "port-owner:notes.note-store"]);
  });
});

describe("signed approvals", () => {
  it("approves only the packet shown, with a key of the approvers file and a role that may approve the gate", async () => {
    const session = await briefed();
    const record = parse(readFileSync(G1_RECORD(session.root), "utf8"));
    expect(record).toMatchObject({ gate: "G1", artifact: "notes", by: "sample-developer", signer: expect.stringMatching(/^SHA256:/), signature: expect.stringContaining("BEGIN SSH SIGNATURE") });
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("pass");

    // The packet of G2 on the domain, once written.
    await api.irWrite(session, "notes");
    const { packetHash } = await api.gatePacket(session, "G2", "notes.domain");
    expect(packetHash).toMatch(/^sha256:/);
    await expect(api.gateApprove(session, "G2", "notes.domain", "sha256:other", OWNER)).rejects.toThrow(/what you were shown is not what the gate shows now/);
    await expect(api.gateApprove(session, "G2", "notes.domain", packetHash!, STRANGER)).rejects.toThrow(/is not in the approvers file/);
    await expect(api.gateApprove(session, "G2", "notes.domain", packetHash!, REVIEWER)).rejects.toThrow(/Android Reviewer has none of the roles that may approve G2 on notes.domain: owner/);
    await expect(api.gateApprove(session, "G2", "notes.domain", packetHash!, "policy@1")).rejects.toThrow(/a policy does not approve/);
    expect((await api.gateApprove(session, "G2", "notes.domain", packetHash!, OWNER)).approval).toMatchObject({ by: "sample-developer" });
  });

  it("a record edited after it was signed, or signed by someone who left the file, no longer counts", async () => {
    const session = await briefed();
    const path = G1_RECORD(session.root);
    const text = readFileSync(path, "utf8");
    writeFileSync(path, text.replace("by: sample-developer", "by: android-reviewer"));
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("needs-human");
    // The signature removed: a record with no signature counts only when an owner ratified it.
    const record = parse(text);
    delete record.signature;
    delete record.signer;
    writeFileSync(path, stringify(record));
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("needs-human");
    writeFileSync(path, text);
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("pass");
    // The owner leaves the approvers file: what they signed no longer counts.
    signApprovers(session.root, PEOPLE.map((p) => (p.id === "sample-developer" ? { ...p, id: "someone-else" } : p)), OWNER);
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("needs-human");
  });
});

describe("what was made before M6a", () => {
  it("an owner ratifies once the unsigned records and the baseline, by the hash of their text; a later edit voids it", async () => {
    const session = await briefed();
    const path = G1_RECORD(session.root);
    const record = parse(readFileSync(path, "utf8"));
    delete record.signature;
    delete record.signer;
    record.by = "sample developer";
    writeFileSync(path, stringify(record));
    rmSync(join(session.root, ".sherpa/ratified.yaml"));
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("needs-human");
    // Without a ratification the baseline from before M6a does not count, and nothing real runs.
    expect(() => acceptedModels(session.root)).toThrow(/the baseline is not signed, and no owner ratified it/);

    expect(() => api.approvalsRatify(session.root, REVIEWER)).toThrow(/only an owner ratifies/);
    expect(api.approvalsRatify(session.root, OWNER)).toEqual({ records: 1, baseline: true });
    expect(() => api.approvalsRatify(session.root, OWNER)).toThrow(/a ratification is given once/);
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("pass");
    expect(acceptedModels(session.root)).toMatchObject({ implementer: expect.any(String) });

    writeFileSync(path, stringify({ ...record, at: "2026-12-12T00:00:00.000Z" }));
    expect((await api.gateRun(session, "G1", "notes")).status).toBe("needs-human");
    const baseline = join(session.root, ".sherpa/evals/baseline.yaml");
    writeFileSync(baseline, readFileSync(baseline, "utf8").replace("acceptedBy:", "acceptedBy: x\nformerly:"));
    expect(() => acceptedModels(session.root)).toThrow(/no owner ratified it/);
  });

  it("a simulated signer stands in for the approvers on a copy that has none, and never over a real chain", async () => {
    const root = sampleCopy({ unsigned: true });
    const sim = api.approversSimulate(root, NOW());
    expect(sim).toMatchObject({ person: "simulated-owner", roles: ["owner", "platform-expert:ios", "platform-expert:android", "port-owner:notes.note-store"] });
    expect(api.approversList(root)).toMatchObject({ ok: true });
    const session = { root, provider: standIn(root), runId: "test", now: NOW };
    await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    const { packetHash } = await api.gatePacket(session, "G1", "notes");
    expect((await api.gateApprove(session, "G1", "notes", packetHash!, sim.key)).approval).toMatchObject({ by: "simulated-owner" });
    expect(() => api.approversSimulate(root, NOW())).toThrow(/already has an approvers file/);
  });
});
