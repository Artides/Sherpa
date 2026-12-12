import { Paths, readYaml, writeYaml } from "../store.js";
import { asArray, type Obj } from "../util.js";
import { answerRoles, signAnswer } from "../answers.js";
import { appendDecision } from "../spec/decisions.js";
import { loadCases } from "../eval/run.js";

export interface Evidence {
  kind: "quote" | "check";
  quote?: string;
  source?: string;
  detail?: string;
  verified?: boolean;
}

export interface Finding {
  id: string;
  check: string;
  layer: "verifier" | "probe" | "risk";
  severity: "blocking" | "advisory";
  element: string;
  message: string;
  evidence: Evidence;
  status: "open" | "accepted" | "rejected" | "escalated" | "upheld" | "dismissed";
  artifactHash: string;
  rounds: { by: "reviewer" | "author" | "human"; action: "flag" | "accept" | "reject" | "uphold" | "dismiss"; evidence?: string; decision?: string; date: string }[];
  /** The hash of the element the finding is about, when the review last raised it: a person's decision holds while it does not change (0059). */
  elementHash?: string;
}

/** What a review check hands in, before the engine has looked at its evidence. */
export interface Flag {
  id: string;
  check: string;
  layer: Finding["layer"];
  element: string;
  message: string;
  evidence?: Evidence;
  /** Whether the check may block the gate when its evidence holds. */
  blocks: boolean;
  /** Whether a program found the evidence where the flag says it is. */
  verified: boolean;
}

/**
 * Settles the flags of a review. A flag without evidence is discarded. A flag blocks only when it may
 * and a program has checked its evidence again; every other flag is advisory and goes to the person who approves.
 */
export function settle(flags: readonly Flag[]): { kept: Omit<Finding, "status" | "artifactHash" | "rounds">[]; discarded: number } {
  const kept: Omit<Finding, "status" | "artifactHash" | "rounds">[] = [];
  let discarded = 0;
  for (const flag of flags) {
    const e = flag.evidence;
    const has = e !== undefined && (e.kind === "quote" ? (e.quote ?? "").trim() !== "" : (e.detail ?? "").trim() !== "");
    if (!has) {
      discarded++;
      continue;
    }
    if (kept.some((k) => k.id === flag.id)) continue;
    kept.push({ id: flag.id, check: flag.check, layer: flag.layer, severity: flag.blocks && flag.verified ? "blocking" : "advisory", element: flag.element, message: flag.message, evidence: { ...e!, verified: flag.verified } });
  }
  return { kept, discarded };
}

export function loadFindings(root: string, gate: string, artifact: string): Finding[] {
  const loaded = readYaml(root, new Paths(root).findings(gate, artifact), "finding.schema.json");
  if (!loaded) return [];
  if (loaded.diagnostics.length > 0) throw new Error(`${loaded.source.file} is not valid: ${loaded.diagnostics[0]!.message}`);
  return asArray<Finding>(loaded.data["findings"]);
}

function save(root: string, gate: string, artifact: string, findings: Finding[], discarded?: number): void {
  const previous = readYaml(root, new Paths(root).findings(gate, artifact), "finding.schema.json");
  writeYaml(new Paths(root).findings(gate, artifact), { gate, artifact, discarded: discarded ?? previous?.data["discarded"] ?? 0, findings }, "Review findings. Written by the engine; answered with \"sherpa finding\".");
}

/**
 * Joins the findings of a new review with what was answered before. A finding the review no longer
 * produces is gone. A finding the author rejected and the review produces again opens a new round;
 * after the last round it is escalated to a person. A person's decision holds while the artifact does not change, or, when
 * `elementHashOf` is given, while the element the finding is about does not change.
 */
/** The kind of G0 case that measures the judge of a layer at a gate. */
export function judgeKind(gate: string, layer: Finding["layer"]): string {
  return layer === "probe" ? "probe" : layer === "risk" ? "risk" : gate === "G3" ? "skill" : "verifier";
}

export function mergeFindings(root: string, gate: string, artifact: string, artifactHash: string, given: ReturnType<typeof settle>, layers: readonly Finding["layer"][], maxRounds: number, now: Date, elementHashOf?: (element: string) => string | undefined, spent?: string): Finding[] {
  // A judge no G0 case measures is unmeasured: what it finds is advisory, never blocking (0076).
  const measured = new Set(loadCases(root).map((c) => c["kind"] as string));
  const fresh = { ...given, kept: given.kept.map((f) => (f.severity === "blocking" && !measured.has(judgeKind(gate, f.layer)) ? { ...f, severity: "advisory" as const } : f)) };
  const stored = loadFindings(root, gate, artifact);
  const date = now.toISOString();
  const merged: Finding[] = stored.filter((f) => !layers.includes(f.layer));
  for (const f of fresh.kept) {
    const prior = stored.find((s) => s.id === f.id);
    const flag = { by: "reviewer" as const, action: "flag" as const, date };
    const elementHash = elementHashOf?.(f.element);
    const hashed = elementHash ? { elementHash } : {};
    if (!prior) {
      const late = spent !== undefined && f.severity === "blocking";
      merged.push({ ...f, status: late ? "escalated" : "open", artifactHash, rounds: late ? [flag, { by: "reviewer", action: "flag", evidence: spent, date }] : [flag], ...hashed });
      continue;
    }
    // A person decided on this element, and the element is as it was: the decision holds though the file changed elsewhere.
    const personDecided = prior.status === "upheld" || prior.status === "dismissed";
    const same = prior.artifactHash === artifactHash || (personDecided && elementHash !== undefined && prior.elementHash === elementHash);
    let status = prior.status;
    let rounds = prior.rounds;
    if (prior.status === "rejected") {
      rounds = [...rounds, flag];
      status = rounds.filter((r) => r.action === "reject").length >= maxRounds ? "escalated" : "open";
    } else if ((prior.status === "upheld" || prior.status === "dismissed" || prior.status === "accepted") && !same) {
      rounds = [...rounds, flag];
      status = "open";
    }
    // The rounds or questions the plan allows for this version are spent: what still blocks goes to a person (0059 §14).
    if (spent && f.severity === "blocking" && (status === "open" || status === "accepted" || status === "rejected")) {
      status = "escalated";
      rounds = [...rounds, { by: "reviewer", action: "flag", evidence: spent, date }];
    }
    merged.push({ ...f, status, artifactHash, rounds, ...hashed });
  }
  save(root, gate, artifact, merged, fresh.discarded);
  return merged;
}

/** What stops a gate: a blocking finding nobody has dismissed. */
export function blocking(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.severity === "blocking" && f.status !== "dismissed" && f.status !== "escalated");
}

export function escalated(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.severity === "blocking" && f.status === "escalated");
}

export function advisory(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.severity === "advisory");
}

function change(root: string, gate: string, artifact: string, id: string, apply: (finding: Finding) => void): Finding {
  const findings = loadFindings(root, gate, artifact);
  const finding = findings.find((f) => f.id === id);
  if (!finding) throw new Error(`${gate} has no finding ${id} on ${artifact}`);
  apply(finding);
  save(root, gate, artifact, findings);
  return finding;
}

/** The author answers a finding: accepts it, or rejects it with evidence. */
export function answerFinding(root: string, gate: string, artifact: string, id: string, action: "accept" | "reject", evidence: string | undefined, now: Date): Finding {
  return change(root, gate, artifact, id, (f) => {
    // A finding a person upheld waits for the author's patch; the person's decision stays its status (0059 §16).
    if (upheldWaiting(f) && action === "accept") {
      f.rounds.push({ by: "author", action, ...(evidence ? { evidence } : {}), date: now.toISOString() });
      return;
    }
    if (f.status !== "open") throw new Error(`the finding ${id} is ${f.status}; only an open finding is answered`);
    if (action === "reject" && (evidence ?? "").trim() === "") throw new Error("a finding is rejected only with evidence");
    f.status = action === "accept" ? "accepted" : "rejected";
    f.rounds.push({ by: "author", action, ...(evidence ? { evidence } : {}), date: now.toISOString() });
  });
}

/** A person decides an escalated finding. The decision goes into the decision log. */
export function decideFinding(root: string, gate: string, artifact: string, id: string, action: "uphold" | "dismiss", key: string, reason: string, log: string, now: Date, portOf?: string): Finding {
  if (reason.trim() === "") throw new Error("a decision on a finding needs its reason");
  return change(root, gate, artifact, id, (f) => {
    if (f.status !== "escalated") throw new Error(`the finding ${id} is ${f.status}; a person decides only after the rounds between author and reviewer`);
    // Signed by a person who may approve the gate the finding belongs to (0052).
    const entry = signAnswer(root, { decision: `The finding ${id} on ${artifact} is ${action === "uphold" ? "upheld" : "dismissed"}: ${reason}`, source: "gate", closes: id }, key, answerRoles({ gate, artifact, ...(portOf ? { portOf } : {}) }), now);
    const decision = appendDecision(root, log, entry, now);
    f.status = action === "uphold" ? "upheld" : "dismissed";
    f.rounds.push({ by: "human", action, evidence: reason, decision, date: now.toISOString() });
  });
}

export function summary(f: Finding): Obj {
  return { id: f.id, severity: f.severity, status: f.status, element: f.element, message: f.message, evidence: f.evidence };
}

/** A finding a person upheld and the author has not patched since: the reviser must patch it (0059 §16). */
export function upheldWaiting(f: Finding): boolean {
  return f.status === "upheld" && f.rounds.at(-1)?.action === "uphold";
}
