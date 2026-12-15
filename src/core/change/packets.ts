import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { stringify } from "yaml";
import { changesDir } from "../backport/change.js";
import { Refused } from "../refused.js";
import { writeText } from "../store.js";

/**
 * The packets a person is shown, kept by their hash with the flow (S1-12, OD-8): `.sherpa/changes/<id>/packets/<hash>.md` (the
 * text) and `<hash>.json` (the object), content-addressed and committed. What a person signed can be read again after a
 * restart, and an act on a hash no packet was staged for is refused.
 */

const fileOf = (hash: string): string => hash.replace(/^sha256:/, "");
export const packetsDir = (root: string, id: string): string => join(changesDir(root), id, "packets");

/** Keeps a packet the flow stages: its text and its object, by hash. Writing it again changes nothing. */
export function storePacket(root: string, id: string, hash: string, text: string, object: unknown): void {
  const base = join(packetsDir(root, id), fileOf(hash));
  if (!existsSync(`${base}.md`)) writeText(`${base}.md`, text);
  if (!existsSync(`${base}.json`)) writeText(`${base}.json`, `${JSON.stringify(object, null, 2)}\n`);
}

/** The text of an object with no words of its own (G1's packet): YAML, as a person reads it. */
export const textOfObject = (object: unknown): string => stringify(object, { lineWidth: 0 });

export function hasPacket(root: string, id: string, hash: string): boolean {
  return existsSync(join(packetsDir(root, id), `${fileOf(hash)}.md`));
}

/** The packet a flow staged under `hash`: its text and its object. */
export function packetText(root: string, id: string, hash: string): { id: string; hash: string; text: string; object: unknown } {
  const base = join(packetsDir(root, id), fileOf(hash));
  if (!existsSync(`${base}.md`)) throw new Refused("packet/unknown", `${id} staged no packet ${hash}`);
  return { id, hash, text: readFileSync(`${base}.md`, "utf8"), object: existsSync(`${base}.json`) ? JSON.parse(readFileSync(`${base}.json`, "utf8")) : null };
}

/** An act on a packet is bound to one the flow staged and kept (S1-12): a hash with no stored packet is refused. */
export function refuseUnseen(root: string, id: string, hash: string): void {
  if (!hasPacket(root, id, hash)) throw new Refused("packet/unseen", `packet/unseen: ${id} staged no packet ${hash}: an act is on a packet the flow showed (flow next stages it, flow packetText reads it)`);
}
