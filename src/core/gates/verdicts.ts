import { basename } from "node:path";
import { Paths, listFiles, readYaml, writeYaml } from "../store.js";

/**
 * A program's verdict on code written under a green light (0183, S2-05): G3's programs passed on this code. Not an approval: no
 * person acts after the green light. G4 counts these; a code hash with none was not written by a flow.
 */
export interface CodeVerdict {
  id: string;
  gate: "G3";
  /** `<ir>@<target>`. */
  artifact: string;
  codeHash: string;
  /** The hash of G3's evidence, as the green light's packet named it. */
  packetHash: string;
  greenLight: string;
  change: string;
  at: string;
}

export const verdictId = (artifact: string, codeHash: string): string => `G3-${artifact}-${codeHash.replace(/^sha256:/, "").slice(0, 12)}`;

export function loadVerdicts(root: string): CodeVerdict[] {
  return listFiles(new Paths(root).verdicts(), ".yaml").flatMap((path) => {
    const loaded = readYaml(root, path, "verdict.schema.json");
    return loaded && loaded.diagnostics.length === 0 && loaded.data["id"] === basename(path, ".yaml") ? [loaded.data as unknown as CodeVerdict] : [];
  });
}

/** The verdict on exactly this code, with the records loaded once. */
export function verdictLookup(root: string): (artifact: string, codeHash: string) => CodeVerdict | undefined {
  const all = loadVerdicts(root);
  return (artifact, codeHash) => all.find((v) => v.artifact === artifact && v.codeHash === codeHash);
}

export function findVerdict(root: string, artifact: string, codeHash: string): CodeVerdict | undefined {
  return verdictLookup(root)(artifact, codeHash);
}

/** Writes G3's verdict on a code hash, once: a verdict already there is kept as it was written. */
export function recordVerdict(root: string, v: Omit<CodeVerdict, "id" | "gate">): CodeVerdict {
  const existing = findVerdict(root, v.artifact, v.codeHash);
  if (existing) return existing;
  const verdict: CodeVerdict = { id: verdictId(v.artifact, v.codeHash), gate: "G3", ...v };
  writeYaml(`${new Paths(root).verdicts()}/${verdict.id}.yaml`, verdict, "G3's programs passed on this code, under the green light it names (0183). Written by the engine; not a person's approval.");
  return verdict;
}
