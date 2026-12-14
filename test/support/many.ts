import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EXAMPLE } from "./stand-in.js";

/**
 * The sample plus `n` draft copies of its feature, each under an ID of its own (S0-07): a larger project for the tests that
 * bound how often a read loads it. No model and no tool; each copy passes `ir check` as the sample's feature does.
 */
export function manyFeatures(n: number): string {
  const root = mkdtempSync(join(tmpdir(), "sherpa-many-"));
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs)|\.swiftpm|\.build|build|\.gradle)$/.test(from) });
  const feature = readFileSync(join(root, ".sherpa", "ir", "notes.feature.yaml"), "utf8");
  for (let i = 1; i <= n; i++) {
    const id = `notes${i}.feature`;
    const text = feature
      .replace(/^id: notes\.feature$/m, `id: ${id}`)
      .replace(/^status: frozen$/m, "status: draft")
      .replace(/^frozen:\n(?:  .*\n)+/m, "");
    writeFileSync(join(root, ".sherpa", "ir", `${id}.yaml`), text);
  }
  return root;
}
