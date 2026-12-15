import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { codeHashOf } from "../src/core/gates/g3.js";
import { planTarget } from "../src/core/generate/plan.js";
import { readLock } from "../src/core/generate/write.js";
import { Workspace } from "../src/core/workspace.js";
import { EXAMPLE } from "./support/stand-in.js";

/** The sample as committed, in a copy: its approval records are unsigned and nobody ratified them. */
function plainCopy(): string {
  process.env["SHERPA_HOME"] = mkdtempSync(join(tmpdir(), "sherpa-home-"));
  const root = mkdtempSync(join(tmpdir(), "sherpa-status-"));
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.swiftpm|\.build)$/.test(from) });
  return root;
}

/**
 * An unsigned G3 record of the iOS code of notes.feature as it is in the copy. The committed records name the code as it was
 * generated on another machine's values (S0-10), so none matches here; this one stands for a record made before signatures.
 */
function recordG3(root: string): string {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, "ios");
  const file = ws.file("notes.feature")!;
  const units = [...plan.units.filter((u) => !u.ir), ...plan.units.filter((u) => u.ir === file.id)];
  const hash = codeHashOf(root, units, readLock(ws, plan), file, "ios", plan.pack);
  const dir = join(root, ".sherpa", "approvals");
  const record = parse(readFileSync(join(dir, "G3-notes.feature@ios-08216fe507aa.yaml"), "utf8"));
  record.id = "G3-notes.feature@ios-current00000";
  record.artifactHash = hash;
  writeFileSync(join(dir, `${record.id}.yaml`), stringify(record));
  return record.id;
}

type Status = { briefs: { id: string; g1: string | null; recorded?: string }[]; irs: { id: string; g2: string | null; recorded?: string }[]; targets: Record<string, { g3: Record<string, string | null>; g3Recorded?: Record<string, string> }> };

describe("status counts the approvals the gates count (S0-09, S-12)", () => {
  it("in a project that does not sign (0179), the sample's unsigned records count as they are", () => {
    const root = plainCopy();
    const g3 = recordG3(root);
    const status = api.status(root) as unknown as Status;
    const feature = status.irs.find((i) => i.id === "notes.feature")!;
    expect(feature.g2).toMatch(/^G2-notes\.feature-/);
    expect(feature.recorded).toBeUndefined();
    expect(status.briefs.find((b) => b.id === "notes")!.g1).toMatch(/^G1-notes-/);
    expect(status.targets["ios"]!.g3["notes.feature"]).toBe(g3);
    const listed = (api.workspaceState(root) as { approvals: { id: string; signed: boolean; counts: boolean }[] }).approvals;
    expect(listed.find((a) => a.id === feature.g2)).toMatchObject({ signed: false, counts: true });
  });

  it("in a project that signs, an unsigned record is recorded, not approved; after approvers simulate it is approved", () => {
    const root = plainCopy();
    api.signingOn(root);
    const g3 = recordG3(root);
    const before = api.status(root) as unknown as Status;
    const feature = before.irs.find((i) => i.id === "notes.feature")!;
    expect(feature.g2).toBeNull();
    expect(feature.recorded).toMatch(/^G2-notes\.feature-/);
    expect(before.briefs.find((b) => b.id === "notes")).toMatchObject({ g1: null, recorded: expect.stringMatching(/^G1-notes-/) });
    expect(before.targets["ios"]!.g3["notes.feature"]).toBeNull();
    expect(before.targets["ios"]!.g3Recorded?.["notes.feature"]).toBe(g3);

    const listed = (api.workspaceState(root) as { approvals: { id: string; signed: boolean; counts: boolean }[] }).approvals;
    expect(listed.find((a) => a.id === feature.recorded)).toMatchObject({ signed: false, counts: false });

    // The simulated owner ratifies the records made before signatures: the same records now count, and nothing is only recorded.
    api.approversSimulate(root);
    const after = api.status(root) as unknown as Status;
    const counted = after.irs.find((i) => i.id === "notes.feature")!;
    expect(counted.g2).toBe(feature.recorded);
    expect(counted.recorded).toBeUndefined();
    expect(after.briefs.find((b) => b.id === "notes")!.g1).toMatch(/^G1-notes-/);
    expect(after.targets["ios"]!.g3["notes.feature"]).toBe(g3);
    expect(after.targets["ios"]!.g3Recorded).toBeUndefined();
    const relisted = (api.workspaceState(root) as { approvals: { id: string; signed: boolean; counts: boolean }[] }).approvals;
    expect(relisted.find((a) => a.id === feature.recorded)).toMatchObject({ signed: false, counts: true });
  });
});
