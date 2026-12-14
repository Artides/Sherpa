import { cpSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { setAllowEnv } from "../src/core/settings.js";
import { ScriptedProvider } from "../src/core/model/scripted.js";
import { frozenSample } from "./support/code-side.js";
import { EXAMPLE } from "./support/stand-in.js";

/** The sample as a clean clone has it: no unit cache, no run log. */
function clone(): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-replay-"));
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.sherpa\/runs|\.swiftpm|\.build|build|\.gradle)$/.test(from) });
  return root;
}

function snapshot(dir: string, under = ""): Record<string, string> {
  const out: Record<string, string> = {};
  for (const name of readdirSync(dir).sort()) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) Object.assign(out, snapshot(full, `${under}${name}/`));
    else out[`${under}${name}`] = readFileSync(full, "utf8");
  }
  return out;
}

describe("D1: replay on a clean clone", () => {
  it("finds nothing to write, remove or call on the sample, no drift, and every draft replays", () => {
    const result = api.replayRun(clone());
    expect(result.targets.map((t) => [t.target, t.wouldWrite, t.wouldRemove, t.wouldCall, t.wouldRevalidate, t.lockChanges])).toEqual([
      ["android", [], [], [], [], false],
      ["ios", [], [], [], [], false],
    ]);
    expect(result.drift).toEqual([]);
    expect(result.ok).toBe(true);
  });

  it("a project-scope value in the environment changes nothing unless the run allows it (S0-10, S-9)", () => {
    const root = clone();
    process.env["SHERPA_IOS_DEVICES"] = "iphone";
    try {
      expect(api.replayRun(root).ok).toBe(true);
      const devices = () => (api.targetShow(root, "ios").targets[0]!.settings as { field: string; value?: string; source?: string; override?: boolean }[]).find((f) => f.field === "devices")!;
      expect(devices()).toMatchObject({ value: "universal" });
      expect(devices().override).toBeUndefined();
      setAllowEnv(true);
      expect(devices()).toMatchObject({ value: "iphone", source: "env SHERPA_IOS_DEVICES", override: true });
      expect(api.replayRun(root).ok).toBe(false);
    } finally {
      setAllowEnv(false);
      delete process.env["SHERPA_IOS_DEVICES"];
    }
  });

  it("names a template file that differs by one byte as a write", () => {
    const root = clone();
    const path = join(root, "generated/ios/Sources/NotesFeature/Flow.swift");
    writeFileSync(path, `${readFileSync(path, "utf8")} `);
    const ios = api.replayRun(root).targets.find((t) => t.target === "ios")!;
    expect(ios.wouldWrite).toContain("generated/ios/Sources/NotesFeature/Flow.swift");
    expect(api.replayRun(root).ok).toBe(false);
  });

  it("names a model unit whose stub changed as a call, and a lock written in another order as a write of the lock", () => {
    const root = clone();
    const stub = join(root, ".sherpa/packs/ios/templates/stubs/useCase.swift.tpl");
    writeFileSync(stub, `${readFileSync(stub, "utf8")}\n`);
    const ios = api.replayRun(root).targets.find((t) => t.target === "ios")!;
    expect(ios.wouldCall).toContain("generated/ios/Sources/NotesFeature/CreateNote.swift");

    const other = clone();
    const lockPath = join(other, "generated/android/sherpa.lock.json");
    const lock = JSON.parse(readFileSync(lockPath, "utf8"));
    lock.files = Object.fromEntries(Object.entries(lock.files).reverse());
    writeFileSync(lockPath, `${JSON.stringify(lock, null, 2)}\n`);
    const android = api.replayRun(other).targets.find((t) => t.target === "android")!;
    expect(android.lockChanges).toBe(true);
    expect(android.wouldWrite).toEqual(["generated/android/sherpa.lock.json"]);
  });

  it("agrees with generate: after a generation the check is quiet, and generate again with a provider that refuses every call writes nothing", async () => {
    const session = await frozenSample();
    await api.generateRun(session, "ios");
    expect(api.replayRun(session.root).targets.find((t) => t.target === "ios")).toMatchObject({ wouldWrite: [], wouldCall: [], lockChanges: false });
    const tree = snapshot(join(session.root, "generated/ios"));
    // A provider that refuses every call: generate must make none.
    const refusing = new ScriptedProvider([], (call) => {
      throw new Error(`no model may be called in a replay: ${call.label}`);
    });
    const again = await api.generateRun({ ...session, provider: refusing, runId: "replay" }, "ios");
    expect(again.ok).toBe(true);
    expect(again.written).toEqual([]);
    expect(snapshot(join(session.root, "generated/ios"))).toEqual(tree);
  });
});
