import { writeText } from "../store.js";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { isMap, isSeq, parseDocument } from "yaml";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { dependencyOrder, providedKind, snapshotOf } from "./link.js";
import { applyAndRecord } from "./operations.js";

/**
 * Writes what only the engine may write into draft IR files: the interface snapshot of every
 * requirement, copied from the provider, and the hash of every bound asset.
 * A frozen file is never touched. Returns the files changed.
 */
export function writeLinks(root: string): string[] {
  const changed: string[] = fillMissingHashes(root);
  // Providers first, so that a dependent copies what was just written.
  const order = dependencyOrder(Workspace.load(root)).map((f) => f.id);
  for (const id of order) {
    const ws = Workspace.load(root);
    const file = ws.file(id);
    if (!file || file.data["status"] === "frozen") continue;
    const set: { path: (string | number)[]; value: unknown }[] = [];
    asArray<Obj>(file.data["requires"]).forEach((requirement, i) => {
      const provider = ws.providerOf(file, requirement);
      const uses = asArray<string>(requirement["uses"]);
      if (!provider || !uses.every((u) => providedKind(provider, u))) return;
      const expected = snapshotOf(provider, uses);
      if (requirement["snapshot"] && hashOf(requirement["snapshot"]) === hashOf(expected)) return;
      set.push({ path: ["requires", i, "snapshot"], value: expected });
    });
    asArray<Obj>(file.data["assets"]).forEach((asset, i) => {
      const path = join(root, asset["path"]);
      if (!existsSync(path)) return;
      const hash = sha256(readFileSync(path));
      if (hash === asset["hash"]) return;
      set.push({ path: ["assets", i, "hash"], value: hash });
    });
    if (set.length === 0) continue;
    writeText(join(root, file.path), applyAndRecord(root, file.path, { kind: "set", by: "link", set }));
    if (!changed.includes(file.path)) changed.push(file.path);
  }
  return changed;
}

/**
 * The schema requires the hash of an asset, and nobody but the engine may write it: a draft that binds an asset
 * without one fails its schema and is not part of the workspace, so the pass above never sees it. This pass reads
 * the YAML alone and gives such an asset its hash.
 */
function fillMissingHashes(root: string): string[] {
  const dir = join(root, ".sherpa", "ir");
  if (!existsSync(dir)) return [];
  const changed: string[] = [];
  for (const name of readdirSync(dir).filter((n) => n.endsWith(".yaml")).sort()) {
    const doc = parseDocument(readFileSync(join(dir, name), "utf8"));
    if (doc.errors.length > 0 || !isMap(doc.contents) || doc.get("status") === "frozen") continue;
    const assets = doc.get("assets");
    if (!isSeq(assets)) continue;
    const set: { path: (string | number)[]; value: unknown }[] = [];
    assets.items.forEach((asset, i) => {
      if (!isMap(asset) || asset.has("hash") || typeof asset.get("path") !== "string") return;
      const path = join(root, asset.get("path") as string);
      if (!existsSync(path)) return;
      set.push({ path: ["assets", i, "hash"], value: sha256(readFileSync(path)) });
    });
    if (set.length === 0) continue;
    const file = join(".sherpa", "ir", name);
    writeText(join(dir, name), applyAndRecord(root, file, { kind: "set", by: "asset-hash", set }));
    changed.push(join(".sherpa", "ir", name));
  }
  return changed;
}
