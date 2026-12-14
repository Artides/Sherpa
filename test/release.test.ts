import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { loadRecord, recordHead } from "../src/core/release.js";
import { RunStop } from "../src/core/model/types.js";
import { OWNER, PEOPLE, REVIEWER, STRANGER, proposal } from "./support/signers.js";
import { sampleCopy } from "./support/stand-in.js";

/**
 * The release record of an app (M16, 0142): identity and version, one owner-signed chain per composition under
 * .sherpa/release/<composition>/, checked on every read. Nothing here calls a model or a build tool.
 */
describe("the release record", () => {
  it("an owner links the identity and cuts releases: each is a new signed version, and the build only grows", () => {
    const root = sampleCopy({ real: true });
    expect(recordHead(root, "notes.app")).toBeUndefined();
    const linked = api.targetLink(root, "ios", ["team=ABCDE12345", "appId@debug=dev.example.notes.debug", "appId@release=dev.example.notes"], { key: OWNER });
    expect(linked.record).toEqual({ version: 1, path: ".sherpa/release/notes.app/0001.yaml" });
    const first = api.releaseCut(root, "notes.app", "1.0.0", OWNER);
    const second = api.releaseCut(root, "notes.app", "1.0.1", OWNER);
    expect([first.build, second.build]).toEqual([1, 2]);
    const shown = api.releaseShow(root, "notes.app");
    expect(shown.problems).toEqual([]);
    expect(shown.head).toMatchObject({ version: 3, release: { version: "1.0.1", build: 2 }, targets: { ios: { team: "ABCDE12345", appId: { debug: "dev.example.notes.debug", release: "dev.example.notes" } } }, signedBy: "sample-developer" });
    expect(shown.history.map((v) => v["version"])).toEqual([1, 2, 3]);
  });

  it("refuses a version signed by someone who is not an owner, and writes nothing", () => {
    const root = sampleCopy({ real: true });
    for (const key of [REVIEWER, STRANGER]) {
      expect(() => api.targetLink(root, "ios", ["team=ABCDE12345"], { key })).toThrow(RunStop);
      expect(() => api.releaseCut(root, "notes.app", "1.0.0", key)).toThrow(RunStop);
    }
    expect(existsSync(join(root, ".sherpa/release/notes.app/0001.yaml"))).toBe(false);
  });

  it("a version edited after it was signed, or out of order, breaks the chain: nothing in it counts", () => {
    const root = sampleCopy({ real: true });
    api.targetLink(root, "ios", ["team=ABCDE12345"], { key: OWNER });
    api.releaseCut(root, "notes.app", "1.0.0", OWNER);
    const second = join(root, ".sherpa/release/notes.app/0002.yaml");
    const text = readFileSync(second, "utf8");

    writeFileSync(second, text.replace("1.0.0", "9.0.0"));
    expect(loadRecord(root, "notes.app").problems.map((p) => p.rule)).toEqual(["release/signer"]);
    expect(recordHead(root, "notes.app")).toBeUndefined();
    expect(() => api.releaseCut(root, "notes.app", "9.0.1", OWNER)).toThrow(/does not hold/);

    writeFileSync(second, text);
    renameSync(second, join(root, ".sherpa/release/notes.app/0003.yaml"));
    expect(loadRecord(root, "notes.app").problems.map((p) => p.rule)).toEqual(["release/chain"]);

    renameSync(join(root, ".sherpa/release/notes.app/0003.yaml"), second);
    writeFileSync(join(root, ".sherpa/release/notes.app/0001.yaml"), readFileSync(join(root, ".sherpa/release/notes.app/0001.yaml"), "utf8").replace("ABCDE12345", "ZZZZZ12345"));
    expect(loadRecord(root, "notes.app").problems.map((p) => p.rule)).toContain("release/chain");
  });

  it("stops counting a version whose signer is no longer an owner", () => {
    const root = sampleCopy({ real: true });
    api.targetLink(root, "ios", ["team=ABCDE12345"], { key: OWNER });
    expect(loadRecord(root, "notes.app").problems).toEqual([]);
    // The owner hands ownership to the reviewer and keeps only the platform roles.
    api.approversSign(root, proposal([{ ...PEOPLE[0]!, roles: ["platform-expert:ios"] }, { ...PEOPLE[1]!, roles: ["owner", "platform-expert:android"] }]), OWNER);
    expect(loadRecord(root, "notes.app").problems.map((p) => p.rule)).toEqual(["release/signer"]);
  });

  it("a release below the current one is refused: release/monotonic", () => {
    const root = sampleCopy({ real: true });
    api.releaseCut(root, "notes.app", "1.2.0", OWNER);
    expect(() => api.releaseCut(root, "notes.app", "1.1.9", OWNER)).toThrow(/release\/monotonic/);
    expect(() => api.releaseCut(root, "notes.app", "1.2", OWNER)).toThrow(/x\.y\.z/);
    expect(api.releaseShow(root, "notes.app").head).toMatchObject({ release: { version: "1.2.0", build: 1 } });
  });

  it("an identity value that breaks its pattern, an id shared by two environments, or a field that is not identity is refused", () => {
    const root = sampleCopy({ real: true });
    expect(() => api.targetLink(root, "ios", ["team=abc"], { key: OWNER })).toThrow(/does not match/);
    expect(() => api.targetLink(root, "ios", ["appId=dev.example.notes"], { key: OWNER })).toThrow(/one value per environment/);
    expect(() => api.targetLink(root, "ios", ["nonsense=1"], { key: OWNER })).toThrow(/declares no setting nonsense/);
    expect(() => api.targetLink(root, "ios", ["appId@debug=dev.example.notes", "appId@release=dev.example.notes"], { key: OWNER })).toThrow(/release\/field|unique|differ/);
    expect(existsSync(join(root, ".sherpa/release/notes.app"))).toBe(false);
  });

  it("a secret is never a value: target link refuses it, and target secret takes only a reference", () => {
    const root = sampleCopy({ real: true });
    expect(() => api.targetLink(root, "ios", ["ascKey=-----BEGIN PRIVATE KEY-----"], { key: OWNER })).toThrow(RunStop);
    expect(() => api.targetSecret(root, "android", "keystorePassword", { ref: "hunter2" })).toThrow(/is not a reference/);
    const stored = api.targetSecret(root, "android", "keystorePassword", { ref: "env:NOTES_STORE_PASSWORD" });
    expect(stored.reference).toBe("env:NOTES_STORE_PASSWORD");
    expect(readFileSync(stored.path, "utf8")).toContain("env:NOTES_STORE_PASSWORD");
    const shown = api.targetShow(root, "android").targets[0]!.settings.find((s) => s["field"] === "keystorePassword")!;
    expect(shown).toMatchObject({ reference: "env:NOTES_STORE_PASSWORD" });
    expect(shown["value"]).toBeUndefined();
  });
});
