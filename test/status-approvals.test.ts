import { cpSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { codeHashOf } from "../src/core/gates/g3.js";
import { recordVerdict } from "../src/core/gates/verdicts.js";
import { planTarget } from "../src/core/generate/plan.js";
import { readLock } from "../src/core/generate/write.js";
import { Workspace } from "../src/core/workspace.js";
import { EXAMPLE } from "./support/stand-in.js";

/** The sample as committed, in a copy: its green lights are unsigned and nobody ratified them. */
function plainCopy(): string {
  process.env["SHERPA_HOME"] = mkdtempSync(join(tmpdir(), "sherpa-home-"));
  const root = mkdtempSync(join(tmpdir(), "sherpa-status-"));
  cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.swiftpm|\.build)$/.test(from) });
  return root;
}

/**
 * G3's verdict on the iOS code of notes.feature as it is in the copy. The committed verdicts name the code as it was generated on
 * another machine's values (S0-10), so none matches here; this one stands for the verdict a flow's green light records (0183).
 */
function recordG3(root: string): string {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, "ios");
  const file = ws.file("notes.feature")!;
  const units = [...plan.units.filter((u) => !u.ir), ...plan.units.filter((u) => u.ir === file.id)];
  const hash = codeHashOf(root, units, readLock(ws, plan), file, "ios", plan.pack);
  return recordVerdict(root, { artifact: "notes.feature@ios", codeHash: hash, packetHash: `sha256:${"0".repeat(64)}`, greenLight: "GL-sample-2", change: "sample", at: "2026-12-01T00:00:00.000Z" }).id;
}

type Status = { briefs: { id: string; confirmed: { greenLight?: string } | null }[]; irs: { id: string; greenLight: string | null }[]; targets: Record<string, { g3: Record<string, string | null> }> };
type Listed = { approvals: { id: string; signed: boolean; counts: boolean }[] };

describe("status counts the green lights the gates count (S0-09, S-12, 0183)", () => {
  it("in a project that does not sign (0179), the sample's unsigned green lights count as they are", () => {
    const root = plainCopy();
    const g3 = recordG3(root);
    const status = api.status(root) as unknown as Status;
    const feature = status.irs.find((i) => i.id === "notes.feature")!;
    expect(feature.greenLight).toBe("GL-sample-2");
    expect(status.briefs.find((b) => b.id === "notes")!.confirmed).toMatchObject({ greenLight: "GL-sample-1" });
    expect(status.targets["ios"]!.g3["notes.feature"]).toBe(g3);
    const listed = (api.workspaceState(root) as unknown as Listed).approvals;
    expect(listed.find((a) => a.id === "GL-sample-2")).toMatchObject({ signed: false, counts: true });
  });

  it("in a project that signs, an unsigned green light is listed and does not count; after approvers simulate it counts", () => {
    const root = plainCopy();
    api.signingOn(root);
    const g3 = recordG3(root);
    const before = api.status(root) as unknown as Status;
    expect(before.irs.find((i) => i.id === "notes.feature")!.greenLight).toBeNull();
    expect(before.briefs.find((b) => b.id === "notes")!.confirmed).toBeNull();
    // G3's verdict is a program's record, not a person's act: signing does not change it.
    expect(before.targets["ios"]!.g3["notes.feature"]).toBe(g3);
    // Nothing silently disappears: the record is listed, and says it does not count.
    const listed = (api.workspaceState(root) as unknown as Listed).approvals;
    expect(listed.find((a) => a.id === "GL-sample-2")).toMatchObject({ signed: false, counts: false });

    // The simulated owner ratifies the records made before signatures: the same green lights now count.
    api.approversSimulate(root);
    const after = api.status(root) as unknown as Status;
    expect(after.irs.find((i) => i.id === "notes.feature")!.greenLight).toBe("GL-sample-2");
    expect(after.briefs.find((b) => b.id === "notes")!.confirmed).toMatchObject({ greenLight: "GL-sample-1" });
    const relisted = (api.workspaceState(root) as unknown as Listed).approvals;
    expect(relisted.find((a) => a.id === "GL-sample-2")).toMatchObject({ signed: false, counts: true });
  });
});
