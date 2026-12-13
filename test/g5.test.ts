import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { rolesFor } from "../src/core/approvers.js";
import { frozenSample } from "./support/code-side.js";
import { withIcon } from "./support/png.js";
import { approveAs, OWNER } from "./support/signers.js";
import { freeze } from "./support/stand-in.js";

const layers = (result: { layers: { name: string; status: string }[] }) => result.layers.map((l) => [l.name, l.status]);
const rules = (result: { layers: { diagnostics: { ruleId: string }[] }[] }) => result.layers.flatMap((l) => l.diagnostics.map((d) => d.ruleId));

/** The sample with its composition frozen, generated and complete at G4, with stand-ins for the models and the build tools. */
async function complete(options: { icon?: boolean } = {}) {
  const session = await frozenSample(undefined, (root) => {
    if (options.icon !== false) withIcon(root);
  });
  await freeze(session, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(session, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
    for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(session, "G3", `${ir}@${target}`);
  }
  return session;
}

/** Links the iOS identity and cuts a release, then writes the release units again, as an owner would. */
async function released(session: Awaited<ReturnType<typeof complete>>, version = "1.0.0") {
  api.targetLink(session.root, "ios", ["team=ABCDE12345", "appId@debug=dev.example.notes.debug", "appId@release=dev.example.notes"], { key: OWNER });
  api.releaseCut(session.root, "notes.app", version, OWNER);
  for (const target of ["ios", "android"]) await api.generateRun(session, target);
}

describe("G5, the release of an app on one target", { timeout: 600_000 }, () => {
  it("is the owner's gate, as every gate but G3 is (no code change: rolesFor already says so)", () => {
    expect(rolesFor("G5", "notes.app@ios")).toEqual(["owner"]);
  });

  it("on the sample, with no release record, waits for a person: release/unlinked, and nobody's team is guessed", async () => {
    const session = await complete({ icon: false });
    const gate = await api.gateRun(session, "G5", "notes.app@ios");
    expect(gate.status).toBe("needs-human");
    expect(layers(gate)).toEqual([["record", "needs-human"]]);
    expect(rules(gate)).toEqual(["release/unlinked"]);
    expect(gate.layers[0]!.diagnostics[0]!.message).toMatch(/sherpa target link ios --set <field>=<value>/);
  });

  it("refuses a placeholder icon, release units that do not carry the record's version, and a missing identity field", async () => {
    const session = await complete({ icon: false });
    api.releaseCut(session.root, "notes.app", "1.0.0", OWNER);
    const gate = await api.gateRun(session, "G5", "notes.app@ios");
    expect(gate.status).toBe("fail");
    expect(rules(gate)).toEqual(expect.arrayContaining(["release/field", "release/units", "release/icon"]));
  });

  it("passes the record, G4, the floors, this machine and the package, then waits for an owner's approval", async () => {
    const session = await complete();
    await released(session);
    const gate = await api.gateRun(session, "G5", "notes.app@ios");
    expect(layers(gate)).toEqual([["record", "pass"], ["g4", "pass"], ["floors", "pass"], ["local", "pass"], ["package", "pass"], ["approval", "needs-human"]]);
    const packet = gate.packet as any;
    expect(packet.release).toEqual({ version: "1.0.0", build: 1 });
    expect(packet.identity).toMatchObject({ team: "ABCDE12345" });
    expect(packet.record).toMatchObject({ version: 2, signedBy: "sample-developer" });
    expect(packet.artifact.hash).toMatch(/^sha256:[0-9a-f]{64}$/);
    expect(packet.fingerprints).toHaveLength(1);
    const { approval } = await approveAs(session, "G5", "notes.app@ios");
    expect(approval).toBeDefined();
    expect((await api.gateRun(session, "G5", "notes.app@ios")).status).toBe("pass");
  });

  it("an approval stops counting when this machine's key or the record's head changes", async () => {
    const session = await complete();
    await released(session);
    await api.gateRun(session, "G5", "notes.app@ios");
    await approveAs(session, "G5", "notes.app@ios");
    expect((await api.gateRun(session, "G5", "notes.app@ios")).status).toBe("pass");
    session.tools.checks = { signing: [{ ok: true, fingerprint: `sha256:${"b".repeat(64)}` }] };
    expect((await api.gateRun(session, "G5", "notes.app@ios")).status).toBe("needs-human");
    delete session.tools.checks;
    expect((await api.gateRun(session, "G5", "notes.app@ios")).status).toBe("pass");
    await released(session, "1.0.1");
    expect((await api.gateRun(session, "G5", "notes.app@ios")).status).toBe("needs-human");
  });

  it("fails on this machine when the upload key is not the one the store knows (uploadCert)", async () => {
    const session = await complete();
    api.targetLink(session.root, "android", [`uploadCert=sha256:${"c".repeat(64)}`, "appId@debug=dev.example.notes.debug", "appId@release=dev.example.notes"], { key: OWNER });
    api.releaseCut(session.root, "notes.app", "1.0.0", OWNER);
    for (const target of ["ios", "android"]) await api.generateRun(session, target);
    api.targetLink(session.root, "android", ["keystore=/tmp/upload.jks", "keyAlias=upload"], { perProject: true });
    api.targetSecret(session.root, "android", "keystorePassword", { ref: "env:HOME" });
    session.tools.checks = { keystore: [{ ok: true, value: `sha256:${"d".repeat(64)}`, fingerprint: `sha256:${"d".repeat(64)}` }] };
    const gate = await api.gateRun(session, "G5", "notes.app@android");
    expect(layers(gate).at(-1)).toEqual(["local", "fail"]);
    expect(gate.layers.at(-1)!.diagnostics[0]!.message).toMatch(/not the one the store knows/);
  });

  it("a floor whose date has passed fails; one due within 90 days warns", async () => {
    const session = await complete();
    await released(session);
    const later = await api.gateRun({ ...session, now: () => new Date("2027-04-02T00:00:00Z") }, "G5", "notes.app@ios");
    expect(layers(later)[2]).toEqual(["floors", "pass"]);
    const pack = session.root + "/.sherpa/packs/ios/pack.yaml";
    const { readFileSync, writeFileSync } = await import("node:fs");
    writeFileSync(pack, readFileSync(pack, "utf8").replace('platform: {ios: "17.0", swift: "6.0", xcode: "27.1"}', 'platform: {ios: "17.0", swift: "6.0", xcode: "26.4"}'));
    for (const target of ["ios", "android"]) await api.generateRun(session, target);
    const soon = await api.gateRun({ ...session, now: () => new Date("2027-02-01T00:00:00Z") }, "G5", "notes.app@ios");
    expect(soon.layers.find((l) => l.name === "floors")!.diagnostics.map((d) => [d.ruleId, d.severity])).toEqual([["floors/sdk-27", "warning"]]);
    const passed = await api.gateRun({ ...session, now: () => new Date("2027-04-02T00:00:00Z") }, "G5", "notes.app@ios");
    expect(layers(passed).find(([name]) => name === "floors")).toEqual(["floors", "fail"]);
  });
});
