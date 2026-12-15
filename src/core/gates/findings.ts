import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parse, stringify } from "yaml";
import { Paths, readYaml, writeYaml, writeText } from "../store.js";
import { asArray, type Obj } from "../util.js";
import { signAnswer } from "../answers.js";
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
  /** A guess of the probe: a question only a person closes (0160, 0161). How many calls raised it and marked it blocking is recorded, never used to decide. */
  question?: Asked;
  /** Why an advisory finding did not block (S0-04, 0177): recorded, never used to decide. */
  advisoryWhy?: AdvisoryWhy;
  /** How many later flags of the same ID the review merged into this one (S0-04): they are not kept apart. */
  merged?: number;
  /**
   * A finding of G2 that does not block, asked of a person during iteration (S2-02): `about` is the file whose element it names
   * (a required file's, when the element is not the reviewed file's own), `proposed` the answer the engine proposes.
   */
  ask?: Ask;
}

/** What the engine proposes to a person about a finding that does not block: keep the IR as it is, or change it (S2-02). */
export interface Ask {
  about: string;
  proposed: "keep" | "change";
}

/**
 * Why a finding is advice and not a block (S0-04, 0177). by-design: its check never blocks. evidence-not-found: a program did
 * not find the quote where the flag says it is. element-not-own: the element is not one of the file's own. author-flag: the
 * judge itself said it does not block. merged: a flag of the same ID that would have blocked was merged into this one (before
 * S2-02: the blocking flag now wins).
 * unmeasured: no G0 case measures the judge, so what it finds advises (0076).
 */
export type AdvisoryWhy = "by-design" | "evidence-not-found" | "element-not-own" | "author-flag" | "merged" | "unmeasured";

/** Of the probe's calls on a file: how many were made, how many raised the guess, how many of those marked it blocking. */
export interface Asked {
  calls: number;
  raised: number;
  blocking: number;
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
  /** A question for a person (a guess of the probe): it holds the gate whatever `blocks` and `verified` say, until a person answers or dismisses it (0161). */
  question?: Asked;
  /** Why it could not block, when the check knows better than "the evidence was not found" (S0-04). */
  why?: AdvisoryWhy;
  /** The file whose element the flag names, when it is not the reviewed file (a required file's element, S2-02). */
  about?: string;
}

/** A flag as `settle` keeps it, before the review's statuses: `about` names the file whose element it is (S2-02). */
export type Kept = Omit<Finding, "status" | "artifactHash" | "rounds"> & { about?: string };

/**
 * Settles the flags of a review. A flag without evidence is discarded. A flag blocks only when it may
 * and a program has checked its evidence again; every other flag is advisory and goes to the person who approves.
 */
export function settle(flags: readonly Flag[]): { kept: Kept[]; discarded: number } {
  const { kept, discarded } = settleTraced(flags);
  return { kept, discarded };
}

/** What `settle` did with one flag (S0-03): kept as a finding, discarded for empty evidence, or merged into the first flag of its ID. */
export type Settled = { outcome: "kept" } | { outcome: "discarded-empty-evidence" } | { outcome: "merged"; into: string };

/** `settle`, with what it did to each flag, in the order of the flags: what the judges' harness records (S0-03). */
export function settleTraced(flags: readonly Flag[]): { kept: Kept[]; discarded: number; outcomes: Settled[] } {
  const kept: Kept[] = [];
  const outcomes: Settled[] = [];
  let discarded = 0;
  for (const flag of flags) {
    const e = flag.evidence;
    const has = e !== undefined && (e.kind === "quote" ? (e.quote ?? "").trim() !== "" : (e.detail ?? "").trim() !== "");
    if (!has) {
      discarded++;
      outcomes.push({ outcome: "discarded-empty-evidence" });
      continue;
    }
    // A question is never turned into advice: it holds the gate until a person closes it (0161).
    const severity: Finding["severity"] = flag.question || (flag.blocks && flag.verified) ? "blocking" : "advisory";
    const why: AdvisoryWhy | undefined = severity === "blocking" ? undefined : (flag.why ?? (flag.blocks ? "evidence-not-found" : "by-design"));
    const made: Kept = { id: flag.id, check: flag.check, layer: flag.layer, severity, element: flag.element, message: flag.message, evidence: { ...e!, verified: flag.verified }, ...(flag.question ? { question: flag.question } : {}), ...(why ? { advisoryWhy: why } : {}), ...(flag.about ? { about: flag.about } : {}) };
    const at = kept.findIndex((k) => k.id === flag.id);
    if (at >= 0) {
      // Flags of one ID are one finding: the blocking one wins, else the first (S2-02); what was merged is counted.
      const first = kept[at]!;
      const merged = (first.merged ?? 0) + 1;
      if (first.severity === "advisory" && severity === "blocking") kept[at] = { ...made, merged };
      else first.merged = merged;
      outcomes.push({ outcome: "merged", into: first.id });
      continue;
    }
    kept.push(made);
    outcomes.push({ outcome: "kept" });
  }
  return { kept, discarded, outcomes };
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
  // A question for a person is not a judgment, and goes to a person whether the probe is measured or not (0161).
  const fresh = { ...given, kept: given.kept.map((f) => (f.severity === "blocking" && !f.question && !measured.has(judgeKind(gate, f.layer)) ? { ...f, severity: "advisory" as const, advisoryWhy: "unmeasured" as const } : f)) };
  const stored = loadFindings(root, gate, artifact);
  const date = now.toISOString();
  const merged: Finding[] = stored.filter((f) => !layers.includes(f.layer));
  for (const { about, ...f } of fresh.kept) {
    const prior = stored.find((s) => s.id === f.id);
    const flag = { by: "reviewer" as const, action: "flag" as const, date };
    const elementHash = elementHashOf?.(f.element);
    const hashed = elementHash ? { elementHash } : {};
    if (f.question) {
      merged.push(questionOf(f, prior, artifactHash, elementHash, date, TO_PERSON));
      continue;
    }
    // At G2, what does not block is asked of a person during iteration (S2-02, P-A): it holds the file until a person keeps the
    // IR as it is (with what answers it) or has it changed. What the engine proposes: change it when a program found the evidence.
    if (gate === "G2" && f.severity === "advisory") {
      const ask: Ask = { about: about ?? artifact, proposed: f.evidence.verified === true ? "change" : "keep" };
      merged.push(questionOf({ ...f, ask }, prior, artifactHash, elementHash, date, ASK_PERSON));
      continue;
    }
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

export const TO_PERSON = "a guess of the implementer goes to a person: answer it (uphold, with the answer the IR must say) or dismiss it with what answers it (\"answered by …\"); 0160";

export const ASK_PERSON = "what a judge found and does not block goes to a person: keep the IR as it is, with what answers it (dismiss, \"answered by …\"), or have it changed (uphold, with what to change); S2-02";

/**
 * A guess as a question for a person (0161). New, or asked again after the element it is about changed: escalated, at once,
 * with no round between author and reviewer. A person's answer or dismissal holds while the element is as it was.
 */
function questionOf(f: Omit<Kept, "about">, prior: Finding | undefined, artifactHash: string, elementHash: string | undefined, date: string, why: string): Finding {
  const hashed = elementHash ? { elementHash } : {};
  const asked = [{ by: "reviewer" as const, action: "flag" as const, date }, { by: "reviewer" as const, action: "flag" as const, evidence: why, date }];
  if (!prior) return { ...f, status: "escalated", artifactHash, rounds: asked, ...hashed };
  const personDecided = prior.status === "upheld" || prior.status === "dismissed";
  const same = prior.artifactHash === artifactHash || (elementHash !== undefined && prior.elementHash === elementHash);
  if (personDecided && same) return { ...f, status: prior.status, artifactHash, rounds: prior.rounds, ...hashed };
  if (prior.status === "escalated") return { ...f, status: "escalated", artifactHash, rounds: prior.rounds, ...hashed };
  return { ...f, status: "escalated", artifactHash, rounds: [...prior.rounds, ...asked], ...hashed };
}

/** What stops a gate: a blocking finding nobody has dismissed, and a finding a person had changed that the IR does not yet say (S2-02). */
export function blocking(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => (f.severity === "blocking" && f.status !== "dismissed" && f.status !== "escalated") || (f.ask !== undefined && upheldWaiting(f)));
}

/** The findings a person is asked about and has not answered yet (S2-02): they hold the gate, as a guess does. */
export function asked(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.ask !== undefined && f.status === "escalated");
}

/** Every finding that waits for a person: an escalated blocking one, a guess, or a finding asked of a person (S2-02). */
export function waitingOnPerson(findings: readonly Finding[]): Finding[] {
  return [...escalated(findings), ...asked(findings)];
}

export function escalated(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.severity === "blocking" && f.status === "escalated");
}

export function advisory(findings: readonly Finding[]): Finding[] {
  return findings.filter((f) => f.severity === "advisory");
}

/**
 * A finding a person made, not a judge (S2-05: what failed after the green light, which the person had changed): kept beside the
 * review's, in place of one with its ID.
 */
export function addPersonFinding(root: string, gate: string, artifact: string, finding: Finding): void {
  save(root, gate, artifact, [...loadFindings(root, gate, artifact).filter((f) => f.id !== finding.id), finding]);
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
    if (f.question || (f.ask && f.status === "escalated")) throw new Error(`the finding ${id} is a question for a person: only a person answers (uphold) or dismisses it (0161, S2-02)`);
    if (f.status !== "open") throw new Error(`the finding ${id} is ${f.status}; only an open finding is answered`);
    if (action === "reject" && (evidence ?? "").trim() === "") throw new Error("a finding is rejected only with evidence");
    f.status = action === "accept" ? "accepted" : "rejected";
    f.rounds.push({ by: "author", action, ...(evidence ? { evidence } : {}), date: now.toISOString() });
  });
}

/** A person decides an escalated finding. The decision goes into the decision log. */
export function decideFinding(root: string, gate: string, artifact: string, id: string, action: "uphold" | "dismiss", key: string | undefined, reason: string, log: string, now: Date): Finding {
  if (reason.trim() === "") throw new Error("a decision on a finding needs its reason");
  let decided: Obj | undefined;
  let asked: Obj | undefined;
  const done = change(root, gate, artifact, id, (f) => {
    if (f.status !== "escalated") throw new Error(`the finding ${id} is ${f.status}; a person decides only after the rounds between author and reviewer`);
    // A guess, or a finding asked of a person, dismissed says what answers it: the dismissals are what calibration learns from (0160, S2-02).
    if ((f.question || f.ask) && action === "dismiss" && !/^answered by\b/i.test(reason.trim())) throw new Error(`${f.question ? "a guess" : "a finding asked of a person"} is kept as the IR says only with what answers it: the reason starts with "answered by" (a rule of the IR's semantics, the pack, a line of a file)`);
    // Signed by the person who decides; any person may (P-C, 0178).
    const entry = signAnswer(root, { decision: `The finding ${id} on ${artifact} is ${action === "uphold" ? "upheld" : "dismissed"}: ${reason}`, source: "gate", closes: id }, key, now);
    const decision = appendDecision(root, log, entry, now);
    f.status = action === "uphold" ? "upheld" : "dismissed";
    f.rounds.push({ by: "human", action, evidence: reason, decision, date: now.toISOString() });
    if (f.question) decided = { finding: f.id, gate, ir: artifact, element: f.element, question: f.message, calls: f.question, decision: action === "uphold" ? "answered" : "dismissed", reason, log, entry: decision, by: entry["by"], artifactHash: f.artifactHash, at: now.toISOString() };
    // What the person answered about a judge's finding feeds the judges' calibration (S2-02): kept, or changed.
    if (f.ask) asked = { finding: f.id, gate, ir: artifact, about: f.ask.about, element: f.element, check: f.check, layer: f.layer, message: f.message, verified: f.evidence.verified === true, ...(f.advisoryWhy ? { advisoryWhy: f.advisoryWhy } : {}), proposed: f.ask.proposed, decision: action === "uphold" ? "change" : "keep", reason, log, entry: decision, by: entry["by"], artifactHash: f.artifactHash, at: now.toISOString() };
  });
  if (decided) keepGuessDecision(root, decided);
  if (asked) keepFindingDecision(root, asked);
  return done;
}

const FINDINGS_CALIBRATION = (root: string) => join(root, ".sherpa", "calibration", "findings.yaml");

/** A person's answer on a finding they were asked about (S2-02): append-only, beside the guesses, for the judges' calibration. */
function keepFindingDecision(root: string, decided: Obj): void {
  const path = FINDINGS_CALIBRATION(root);
  mkdirSync(dirname(path), { recursive: true });
  writeText(path, `# What people answered on the judges' findings they were asked about: keep the IR as it is, or change it. Written by the engine; the judges' calibration reads it (S2-02).\n${stringify([...findingDecisions(root), decided], { lineWidth: 0 })}`);
}

/** Every answer a person gave on a finding they were asked about, in order (S2-02). */
export function findingDecisions(root: string): Obj[] {
  const path = FINDINGS_CALIBRATION(root);
  return existsSync(path) ? ((parse(readFileSync(path, "utf8")) as Obj[] | null) ?? []) : [];
}

const CALIBRATION = (root: string) => join(root, ".sherpa", "calibration", "guesses.yaml");

/** A person's decision on a guess, kept apart from the findings, which go when the probe stops asking: append-only (0161). */
function keepGuessDecision(root: string, decided: Obj): void {
  const path = CALIBRATION(root);
  mkdirSync(dirname(path), { recursive: true });
  writeText(path, `# The decisions of people on the probe's guesses: answered (the IR must say it) or dismissed (what answers it). Written by the engine; the probe's calibration reads it (0161).\n${stringify([...guessDecisions(root), decided], { lineWidth: 0 })}`);
}

export interface GuessDecision {
  finding: string;
  gate: string;
  ir: string;
  element: string;
  question: string;
  calls: Asked;
  decision: "answered" | "dismissed";
  reason: string;
  log: string;
  entry: string;
  by: string;
  artifactHash: string;
  at: string;
}

/** Every decision a person took on a guess, in order: the calibration input of the probe (0160, 0161). */
export function guessDecisions(root: string): GuessDecision[] {
  const path = CALIBRATION(root);
  return existsSync(path) ? ((parse(readFileSync(path, "utf8")) as GuessDecision[] | null) ?? []) : [];
}

export function summary(f: Finding): Obj {
  return { id: f.id, severity: f.severity, status: f.status, element: f.element, message: f.message, evidence: f.evidence, ...(f.question ? { question: f.question } : {}), ...(f.ask ? { ask: f.ask } : {}) };
}

/** A finding a person upheld and the author has not patched since: the reviser must patch it (0059 §16). */
export function upheldWaiting(f: Finding): boolean {
  return f.status === "upheld" && f.rounds.at(-1)?.action === "uphold";
}
