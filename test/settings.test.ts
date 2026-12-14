import { chmodSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { Adapter, type Exec } from "../src/core/generate/adapter.js";
import { machinePath, osSecrets, packSecretProblems, projectMachinePath, resolveSetting, settingOf, settingsProblems } from "../src/core/settings.js";
import { Workspace } from "../src/core/workspace.js";
import { OWNER } from "./support/signers.js";
import { sampleCopy } from "./support/stand-in.js";

/** The settings of a pack (M16, 0141): one resolver for every field, by scope, and secrets only by reference. */
describe("pack settings", () => {
  const saved = { ...process.env };
  afterEach(() => {
    for (const key of Object.keys(process.env)) if (!(key in saved)) delete process.env[key];
    Object.assign(process.env, saved);
  });

  const destination = (root: string) => {
    const ws = Workspace.load(root);
    const pack = ws.packs.get("ios")!;
    return resolveSetting(ws, pack, settingOf(pack, "destination")!);
  };

  it("a machine value comes from the environment first, then this project's file, then this machine's file", () => {
    const root = sampleCopy({ real: true });
    mkdirSync(join(machinePath(), ".."), { recursive: true });
    const before = (() => {
      try {
        return readFileSync(machinePath(), "utf8");
      } catch {
        return undefined;
      }
    })();
    try {
      writeFileSync(machinePath(), "ios:\n  destination: platform=iOS Simulator,name=machine\n");
      expect(destination(root)).toMatchObject({ value: "platform=iOS Simulator,name=machine", scope: "machine" });
      api.targetLink(root, "ios", ["destination=platform=iOS Simulator,name=project"], { perProject: true });
      expect(readFileSync(projectMachinePath(root), "utf8")).toContain("name=project");
      expect(destination(root).value).toBe("platform=iOS Simulator,name=project");
      process.env["SHERPA_IOS_DESTINATION"] = "platform=iOS Simulator,name=env";
      expect(destination(root)).toMatchObject({ value: "platform=iOS Simulator,name=env", source: "env SHERPA_IOS_DESTINATION" });
    } finally {
      if (before === undefined) writeFileSync(machinePath(), "");
      else writeFileSync(machinePath(), before);
    }
  });

  it("an identity value comes from the release record; the environment overrides it only when asked to, and says so", () => {
    const root = sampleCopy({ real: true });
    api.targetLink(root, "ios", ["team=ABCDE12345"], { key: OWNER });
    const team = () => {
      const ws = Workspace.load(root);
      const pack = ws.packs.get("ios")!;
      return resolveSetting(ws, pack, settingOf(pack, "team")!, { app: "notes.app" });
    };
    expect(team()).toMatchObject({ value: "ABCDE12345", scope: "identity" });
    process.env["SHERPA_IOS_TEAM"] = "ZZZZZ99999";
    expect(team().value).toBe("ABCDE12345");
    process.env["SHERPA_IDENTITY_OVERRIDE"] = "1";
    expect(team()).toMatchObject({ value: "ZZZZZ99999", override: true });
  });

  it("refuses a machine value in the project's config, and an identity value in a machine's file: settings/out-of-scope", () => {
    const root = sampleCopy({ real: true });
    const config = join(root, ".sherpa/config.yaml");
    writeFileSync(config, `${readFileSync(config, "utf8")}\nsettings:\n  ios:\n    destination: platform=iOS Simulator,name=committed\n`);
    writeFileSync(projectMachinePath(root), "ios:\n  team: ABCDE12345\n");
    const problems = settingsProblems(Workspace.load(root));
    expect(problems.filter((p) => p.rule === "settings/out-of-scope").map((p) => p.message)).toEqual([expect.stringMatching(/ios\.destination is a machine value/), expect.stringMatching(/ios\.team is an identity value/)]);
  });

  it("a pack command that puts a secret in its arguments is refused: pack/secret-in-argv", () => {
    const root = sampleCopy({ real: true });
    const pack = Workspace.load(root).packs.get("android")!;
    expect(packSecretProblems(pack)).toEqual([]);
    const bad = { ...pack, manifest: { ...pack.manifest, adapter: { ...(pack.manifest["adapter"] as object), sign: { run: ["jarsigner", "-storepass", "{keystorePassword}"] } } } };
    expect(packSecretProblems(bad)).toEqual([expect.stringMatching(/keystorePassword.*secret.*env/)]);
  });

  it("a secret reaches a command only in its environment, and never shows in what the command printed", async () => {
    const root = sampleCopy({ real: true });
    process.env["NOTES_STORE_PASSWORD"] = "correct-horse-battery";
    api.targetSecret(root, "android", "keystorePassword", { ref: "env:NOTES_STORE_PASSWORD" });
    api.targetSecret(root, "android", "keyPassword", { ref: "env:NOTES_STORE_PASSWORD" });
    const seen: { args: string[]; env: Record<string, string> | undefined }[] = [];
    const exec: Exec = async (_program, args, options) => (seen.push({ args, env: options.env }), { code: 0, output: "signed with correct-horse-battery", timedOut: false });
    api.targetLink(root, "android", ["keystore=/tmp/upload.jks", "keyAlias=upload", "gradle=/opt/gradle", "sdk=/opt/sdk"], { perProject: true });
    const ws = Workspace.load(root);
    const adapter = new Adapter(ws, ws.packs.get("android")!, exec);
    adapter.env = "release";
    const ran = await adapter.run("package", { Product: "Notes" });
    expect(seen.at(-1)!.args.join(" ")).not.toContain("correct-horse-battery");
    expect(seen.at(-1)!.env).toMatchObject({ SHERPA_STORE_PASSWORD: "correct-horse-battery" });
    expect(ran.output).not.toContain("correct-horse-battery");
    expect(JSON.stringify(api.targetShow(root, "android"))).not.toContain("correct-horse-battery");
  });

  it("reads a file reference only when nobody but its owner can read the file, and the keychain through security", () => {
    const dir = mkdtempSync(join(tmpdir(), "sherpa-secret-"));
    const file = join(dir, "password");
    writeFileSync(file, "s3cret\n");
    chmodSync(file, 0o644);
    expect(osSecrets(`file:${file}`).problem).toMatch(/can be read by others/);
    chmodSync(file, 0o600);
    expect(osSecrets(`file:${file}`).value).toBe("s3cret");
    const security = join(dir, "security");
    writeFileSync(security, `#!/bin/sh\n[ "$1" = find-generic-password ] && [ "$3" = sherpa.android.keyPassword ] && echo from-keychain && exit 0\nexit 44\n`);
    chmodSync(security, 0o755);
    process.env["SHERPA_SECURITY"] = security;
    expect(osSecrets("keychain:sherpa.android.keyPassword/abc").value).toBe("from-keychain");
    expect(osSecrets("keychain:sherpa.android.other/abc").problem).toMatch(/has no item/);
  });
});
