import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { Adapter, type Exec } from "../src/core/generate/adapter.js";
import { ensureTool, toolsOf, type ToolPin } from "../src/core/generate/tools.js";
import { settingsDir } from "../src/core/signing.js";
import { sha256 } from "../src/core/util.js";
import { Workspace } from "../src/core/workspace.js";
import { sampleCopy } from "./support/stand-in.js";

const ZIP = new TextEncoder().encode("a Gradle distribution, as far as this test knows");
const PIN: ToolPin = { version: "9.9.9", url: "https://services.gradle.org/distributions/gradle-{version}-bin.zip", sha256: sha256(ZIP), program: "gradle-{version}/bin/gradle" };

/** `unzip` as the engine calls it: makes the distribution's folder in the destination, and says what it was asked. */
function unzipper(calls: string[][]): Exec {
  return async (program, args) => {
    calls.push([program, ...args]);
    const dest = args[args.indexOf("-d") + 1]!;
    mkdirSync(join(dest, "gradle-9.9.9", "bin"), { recursive: true });
    writeFileSync(join(dest, "gradle-9.9.9", "bin", "gradle"), "#!/bin/sh\n");
    return { code: 0, output: "", timedOut: false };
  };
}

describe("the tools a pack pins and the engine downloads (0082, amended by 0141)", () => {
  it("the Android pack pins Gradle with the official hash of its distribution", () => {
    const ws = Workspace.load(sampleCopy({ real: true }));
    const pin = toolsOf(ws.packs.get("android")!)["gradle"]!;
    expect(pin).toEqual({ version: "8.11.1", url: "https://services.gradle.org/distributions/gradle-{version}-bin.zip", sha256: "sha256:f397b287023acdba1e9f6fc5ea72d22dd63669d59ed4a289a29b1a76eee151c6", program: "gradle-{version}/bin/gradle" });
    expect(readFileSync(join(__dirname, "..", "packs", "android", "pack.yaml"), "utf8")).toContain('gradle: {scope: machine, type: path, group: build, provide: tool');
  });

  it("downloads a pinned version once, checks its hash, unpacks it into the cache, and takes it from there afterwards", async () => {
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const fetched: string[] = [];
    const calls: string[][] = [];
    const tools = { cache, exec: unzipper(calls), fetch: async (url: string) => (fetched.push(url), ZIP) };
    const first = await ensureTool("gradle", PIN, tools);
    expect(first).toEqual({ name: "gradle", path: join(cache, "gradle", "gradle-9.9.9", "bin", "gradle"), version: "9.9.9", downloaded: true });
    expect(existsSync(first.path)).toBe(true);
    expect(fetched).toEqual(["https://services.gradle.org/distributions/gradle-9.9.9-bin.zip"]);
    expect(calls[0]!.slice(0, 3)).toEqual(["unzip", "-q", "-o"]);
    expect(readdirSync(join(cache, "gradle"))).toEqual(["gradle-9.9.9"]);
    expect(await ensureTool("gradle", PIN, tools)).toMatchObject({ path: first.path, downloaded: false });
    expect(fetched).toHaveLength(1);
  });

  it("refuses a download whose hash is not the pinned one, and unpacks nothing", async () => {
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const calls: string[][] = [];
    const tampered = new TextEncoder().encode("something else");
    await expect(ensureTool("gradle", PIN, { cache, exec: unzipper(calls), fetch: async () => tampered })).rejects.toThrow(/has the hash sha256:[0-9a-f]{64}, not the pinned sha256:[0-9a-f]{64}: refused/);
    expect(calls).toEqual([]);
    expect(existsSync(join(cache, "gradle", "gradle-9.9.9"))).toBe(false);
  });

  it("is what the Android pack's commands run when this machine names no Gradle; a Gradle this machine names wins", async () => {
    const root = sampleCopy({ real: true });
    const machine = join(settingsDir(), "machine.yaml");
    const before = readFileSync(machine, "utf8");
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const pinned = join(cache, "gradle", "gradle-8.11.1", "bin", "gradle");
    mkdirSync(join(pinned, ".."), { recursive: true });
    writeFileSync(pinned, "#!/bin/sh\n");
    const ran: string[][] = [];
    const exec: Exec = async (program, args) => (ran.push([program, ...args]), { code: 0, output: "", timedOut: false });
    const cached = process.env["SHERPA_CACHE"];
    process.env["SHERPA_CACHE"] = cache;
    try {
      writeFileSync(machine, before.replace(/^  gradle: .*\n/m, ""));
      const ws = Workspace.load(root);
      await new Adapter(ws, ws.packs.get("android")!, exec).run("build", { slug: "notes-domain" });
      expect(ran[0]![2]).toBe(pinned);
      writeFileSync(machine, before.replace(/^  gradle: .*$/m, "  gradle: /opt/elsewhere/gradle-8.11.1/bin/gradle"));
      await new Adapter(ws, ws.packs.get("android")!, exec).run("build", { slug: "notes-domain" });
      expect(ran[1]![2]).toBe("/opt/elsewhere/gradle-8.11.1/bin/gradle");
    } finally {
      writeFileSync(machine, before);
      if (cached === undefined) delete process.env["SHERPA_CACHE"];
      else process.env["SHERPA_CACHE"] = cached;
    }
  });
});
