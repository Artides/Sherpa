import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { Adapter, type Exec } from "../src/core/generate/adapter.js";
import { ensureGradle, gradleUrl, PINNED_GRADLE } from "../src/core/generate/gradle.js";
import { sha256 } from "../src/core/util.js";
import { Workspace } from "../src/core/workspace.js";
import { sampleCopy } from "./support/stand-in.js";

const ZIP = new TextEncoder().encode("a Gradle distribution, as far as this test knows");
const PINS = { "9.9.9": sha256(ZIP) };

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

describe("the Gradle the engine pins and downloads (0082)", () => {
  it("knows the official hash of the version the Android pack pins", () => {
    const pack = readFileSync(join(__dirname, "..", "packs", "android", "pack.yaml"), "utf8");
    const version = /gradle: "([\d.]+)"/.exec(pack)![1]!;
    expect(PINNED_GRADLE[version]).toBe("sha256:f397b287023acdba1e9f6fc5ea72d22dd63669d59ed4a289a29b1a76eee151c6");
    expect(gradleUrl(version)).toBe("https://services.gradle.org/distributions/gradle-8.11.1-bin.zip");
  });

  it("downloads a pinned version once, checks its hash, unpacks it into the cache, and takes it from there afterwards", async () => {
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const fetched: string[] = [];
    const calls: string[][] = [];
    const tools = { cache, pins: PINS, exec: unzipper(calls), fetch: async (url: string) => (fetched.push(url), ZIP) };
    const first = await ensureGradle("9.9.9", tools);
    expect(first).toEqual({ path: join(cache, "gradle", "gradle-9.9.9", "bin", "gradle"), version: "9.9.9", downloaded: true });
    expect(existsSync(first.path)).toBe(true);
    expect(fetched).toEqual(["https://services.gradle.org/distributions/gradle-9.9.9-bin.zip"]);
    expect(calls[0]!.slice(0, 3)).toEqual(["unzip", "-q", "-o"]);
    expect(readdirSync(join(cache, "gradle"))).toEqual(["gradle-9.9.9"]);
    expect(await ensureGradle("9.9.9", tools)).toMatchObject({ path: first.path, downloaded: false });
    expect(fetched).toHaveLength(1);
  });

  it("refuses a download whose hash is not the pinned one, and unpacks nothing", async () => {
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const calls: string[][] = [];
    const tampered = new TextEncoder().encode("something else");
    await expect(ensureGradle("9.9.9", { cache, pins: PINS, exec: unzipper(calls), fetch: async () => tampered })).rejects.toThrow(/has the hash sha256:[0-9a-f]{64}, not the pinned sha256:[0-9a-f]{64}: refused/);
    expect(calls).toEqual([]);
    expect(existsSync(join(cache, "gradle", "gradle-9.9.9"))).toBe(false);
  });

  it("refuses a version it has no hash for, before any download", async () => {
    let fetched = false;
    await expect(ensureGradle("7.0", { cache: mkdtempSync(join(tmpdir(), "sherpa-cache-")), fetch: async () => ((fetched = true), ZIP) })).rejects.toThrow(/pins no hash for Gradle 7.0 \(it knows 8.11.1\)/);
    expect(fetched).toBe(false);
  });

  it("is what the Android pack's commands run when the config names no Gradle; a Gradle the config names wins", async () => {
    const root = sampleCopy({ real: true });
    const config = join(root, ".sherpa", "config.yaml");
    // The sample names no Gradle (0082, M10 question 6); a config that names one is made here.
    const bare = readFileSync(config, "utf8").replace(/^    gradle: .*\n/m, "");
    const named = bare.replace(/^  android:\n/m, "  android:\n    gradle: /opt/elsewhere/gradle-8.11.1/bin/gradle\n");
    expect(named).not.toBe(bare);
    writeFileSync(config, bare);
    const cache = mkdtempSync(join(tmpdir(), "sherpa-cache-"));
    const pinned = join(cache, "gradle", "gradle-8.11.1", "bin", "gradle");
    mkdirSync(join(pinned, ".."), { recursive: true });
    writeFileSync(pinned, "#!/bin/sh\n");
    const ran: string[][] = [];
    const exec: Exec = async (program, args) => (ran.push([program, ...args]), { code: 0, output: "", timedOut: false });
    const before = process.env["SHERPA_CACHE"];
    process.env["SHERPA_CACHE"] = cache;
    try {
      const ws = Workspace.load(root);
      await new Adapter(ws, ws.packs.get("android")!, exec).run("build", { slug: "notes-domain" });
      expect(ran[0]![2]).toBe(pinned);
      writeFileSync(config, named);
      const again = Workspace.load(root);
      await new Adapter(again, again.packs.get("android")!, exec).run("build", { slug: "notes-domain" });
      expect(ran[1]![2]).toMatch(/gradle-8\.11\.1\/bin\/gradle$/);
      expect(ran[1]![2]).not.toBe(pinned);
    } finally {
      if (before === undefined) delete process.env["SHERPA_CACHE"];
      else process.env["SHERPA_CACHE"] = before;
    }
  });
});
