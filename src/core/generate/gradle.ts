import { chmodSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { sha256 } from "../util.js";
import { realExec, type Exec } from "./adapter.js";

/**
 * The Gradle versions the engine can download, with the SHA-256 of their official distribution (`-bin.zip`) as
 * services.gradle.org publishes it. A pack pins a version (`platform.gradle`); the engine refuses one it has no hash for, and
 * refuses a download whose hash is not this one (0082).
 */
export const PINNED_GRADLE: Readonly<Record<string, string>> = {
  "8.11.1": "sha256:f397b287023acdba1e9f6fc5ea72d22dd63669d59ed4a289a29b1a76eee151c6",
};

export const gradleUrl = (version: string): string => `https://services.gradle.org/distributions/gradle-${version}-bin.zip`;

/** Where downloaded tools live: outside every project, per user. `SHERPA_CACHE`, else `~/.cache/sherpa`. */
export function toolsCacheDir(): string {
  return process.env["SHERPA_CACHE"] ?? join(homedir(), ".cache", "sherpa");
}

export interface GradleTools {
  /** Gets the bytes at a URL. Replaced in tests; no test downloads. */
  fetch?: (url: string) => Promise<Uint8Array>;
  /** Runs `unzip`. */
  exec?: Exec;
  cache?: string;
  /** Other pinned hashes, for tests: the real table is the engine's. */
  pins?: Readonly<Record<string, string>>;
}

const realFetch = async (url: string): Promise<Uint8Array> => {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`the download of ${url} failed: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
};

/**
 * The `gradle` program of a pinned version: from the cache when it is there, else downloaded, checked against the pinned hash,
 * unpacked and moved into the cache in one step, so a half-done download is never taken for a tool.
 */
export async function ensureGradle(version: string, tools: GradleTools = {}): Promise<{ path: string; version: string; downloaded: boolean }> {
  const expected = (tools.pins ?? PINNED_GRADLE)[version];
  if (!expected) throw new Error(`the engine pins no hash for Gradle ${version} (it knows ${Object.keys(tools.pins ?? PINNED_GRADLE).join(", ")}); set adapters.android.gradle to a Gradle of that version, or use a pack that pins one the engine knows`);
  const home = join(tools.cache ?? toolsCacheDir(), "gradle");
  const program = join(home, `gradle-${version}`, "bin", "gradle");
  if (existsSync(program)) return { path: program, version, downloaded: false };
  const bytes = await (tools.fetch ?? realFetch)(gradleUrl(version));
  const got = sha256(bytes);
  if (got !== expected) throw new Error(`the download of Gradle ${version} has the hash ${got}, not the pinned ${expected}: refused, nothing was unpacked`);
  mkdirSync(home, { recursive: true });
  const work = mkdtempSync(join(home, `.download-${version}-`));
  try {
    const zip = join(work, `gradle-${version}-bin.zip`);
    writeFileSync(zip, bytes);
    const unzip = await (tools.exec ?? realExec)("unzip", ["-q", "-o", zip, "-d", work], { cwd: work, timeoutMs: 300_000 });
    const unpacked = join(work, `gradle-${version}`);
    if (unzip.code !== 0 || !existsSync(join(unpacked, "bin", "gradle"))) throw new Error(`unzip could not unpack Gradle ${version}: ${unzip.output.trim().slice(0, 400) || `exit ${unzip.code}`}`);
    chmodSync(join(unpacked, "bin", "gradle"), 0o755);
    if (!existsSync(program)) renameSync(unpacked, join(home, `gradle-${version}`));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  return { path: program, version, downloaded: true };
}
