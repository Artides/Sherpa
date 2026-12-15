import { readFileSync } from "node:fs";
import { parse } from "yaml";
import { answerProblem } from "../answers.js";
import { loadApprovers } from "../approvers.js";
import { changesDir, type BriefConfirmation } from "../backport/change.js";
import { listFiles } from "../store.js";
import type { Obj } from "../util.js";
import { GREEN_LIGHT, loadApprovals, approvalHolds } from "./approvals.js";

/** The entry a brief's confirmation signs: what the person confirmed, and the packet they were shown. */
export const briefEntry = (change: string, c: Pick<BriefConfirmation, "id" | "hash" | "packet">): Obj => ({ change, brief: c.id, hash: c.hash, packet: c.packet });

/**
 * Whether a person confirmed this brief as it is now (0183): in a flow's record, as a recorded answer that holds, or named by a
 * green light that counts (the brief a flow froze its IR from). A confirmation is not an approval: G1's last layer reads it.
 */
export function briefConfirmed(root: string, briefId: string, hash: string): { by: string; at: string; change?: string; greenLight?: string } | undefined {
  const approvers = loadApprovers(root);
  for (const path of listFiles(changesDir(root), ".yaml")) {
    const data = parse(readFileSync(path, "utf8")) as Obj | null;
    const c = (data?.["confirmed"] as Obj | undefined)?.["brief"] as BriefConfirmation | undefined;
    if (!c || c.id !== briefId || c.hash !== hash) continue;
    const change = String(data!["id"]);
    if (answerProblem({ ...briefEntry(change, c), by: c.by, at: c.at, ...(c.signer ? { signer: c.signer } : {}), ...(c.signature ? { signature: c.signature } : {}) }, approvers) === undefined) return { by: c.by, at: c.at, change };
  }
  const holds = approvalHolds(root);
  const lit = loadApprovals(root).find((a) => a.gate === GREEN_LIGHT && a.brief?.id === briefId && a.brief.hash === hash && holds(a));
  return lit ? { by: lit.by, at: lit.at, greenLight: lit.id } : undefined;
}
