import { chmodSync, existsSync, mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tempFolder } from "../random.js";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { sha256, type Obj } from "../util.js";
import type { Pack } from "../workspace.js";
import { realExec, type Exec } from "./adapter.js";

/**
 * The tools a pack pins (M16, amends 0082): `tools: {<name>: {version, url, sha256, program}}` in the pack. The engine downloads
 * one into the user's cache once, checks it against the hash the installed pack holds (which G0's `packs` group covers, so a
 * changed pin goes through G0 as 0082 wants), unpacks it, and moves it into the cache in one step, so a half-done download is
 * never taken for a tool. A setting with `provide: tool` gets the path of its program.
 */

export interface ToolPin {
  version: string;
  url: string;
  sha256: string;
  program: string;
}

/** Where downloaded tools live: outside every project, per user. `SHERPA_CACHE`, else `~/.cache/sherpa`. */
export function toolsCacheDir(): string {
  return process.env["SHERPA_CACHE"] ?? join(homedir(), ".cache", "sherpa");
}

export interface ToolOptions {
  /** Gets the bytes at a URL. Replaced in tests; no test downloads. */
  fetch?: (url: string) => Promise<Uint8Array>;
  /** Runs `unzip` or `tar`. */
  exec?: Exec;
  cache?: string;
}

const realFetch = async (url: string): Promise<Uint8Array> => {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`the download of ${url} failed: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
};

const fill = (text: string, pin: ToolPin): string => text.replaceAll("{version}", pin.version);

/** The pins of a pack, by tool name. */
export function toolsOf(pack: Pack): Record<string, ToolPin> {
  return ((pack.manifest["tools"] ?? {}) as Record<string, ToolPin>);
}

/** The program of a pinned tool: from the cache when it is there, else downloaded, checked, unpacked and moved in at once. */
export async function ensureTool(name: string, pin: ToolPin, options: ToolOptions = {}): Promise<{ name: string; path: string; version: string; downloaded: boolean }> {
  const home = join(options.cache ?? toolsCacheDir(), name);
  // The archive's top folder lands under <cache>/<name>, as 0082 left it (gradle/gradle-8.11.1/bin/gradle): a pin's program
  // names its version, so two versions never share a folder.
  const top = fill(pin.program, pin).split("/")[0]!;
  const folder = join(home, top);
  const program = join(home, fill(pin.program, pin));
  if (existsSync(program)) return { name, path: program, version: pin.version, downloaded: false };
  const url = fill(pin.url, pin);
  const bytes = await (options.fetch ?? realFetch)(url);
  const got = sha256(bytes);
  if (got !== pin.sha256) throw new Error(`the download of ${name} ${pin.version} has the hash ${got}, not the pinned ${pin.sha256}: refused, nothing was unpacked`);
  mkdirSync(home, { recursive: true });
  const work = tempFolder(join(home, `.download-${pin.version}-`));
  try {
    const archive = join(work, url.split("/").at(-1)!);
    writeFileSync(archive, bytes);
    const unpackTo = join(work, "unpacked");
    mkdirSync(unpackTo);
    const unpack = /\.zip$/.test(archive) ? ["unzip", ["-q", "-o", archive, "-d", unpackTo]] : ["tar", ["-xzf", archive, "-C", unpackTo]];
    const ran = await (options.exec ?? realExec)(unpack[0] as string, unpack[1] as string[], { cwd: work, timeoutMs: 300_000 });
    const inside = join(unpackTo, fill(pin.program, pin));
    if (ran.code !== 0 || !existsSync(inside)) throw new Error(`${unpack[0]} could not unpack ${name} ${pin.version}: ${ran.output.trim().slice(0, 400) || `exit ${ran.code}, and ${fill(pin.program, pin)} is not inside`}`);
    chmodSync(inside, 0o755);
    if (!existsSync(program)) {
      mkdirSync(dirname(folder), { recursive: true });
      renameSync(join(unpackTo, top), folder);
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  return { name, path: program, version: pin.version, downloaded: true };
}

/** Every pinned tool of a pack, or one. */
export async function ensureTools(pack: Pack, only?: string, options: ToolOptions = {}): Promise<{ name: string; path: string; version: string; downloaded: boolean }[]> {
  const pins = toolsOf(pack);
  if (only && !pins[only]) throw new Error(`the pack ${pack.target} pins no tool ${only} (it pins ${Object.keys(pins).join(", ") || "none"})`);
  const out = [];
  for (const [name, pin] of Object.entries(pins)) if (!only || name === only) out.push(await ensureTool(name, pin, options));
  return out;
}

/** The pin of a tool by name across the packs of a workspace, for the old `tools gradle`. */
export function pinOf(packs: Iterable<Pack>, name: string): { pack: Pack; pin: ToolPin } | undefined {
  for (const pack of packs) {
    const pin = toolsOf(pack)[name];
    if (pin) return { pack, pin };
  }
  return undefined;
}

export type { Obj };
