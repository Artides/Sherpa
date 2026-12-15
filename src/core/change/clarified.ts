import { irsOf, type ChangeRecord } from "../backport/change.js";
import { loadFindings, waitingOnPerson, type Finding } from "../gates/findings.js";
import { elementIds, sourcedElements } from "../ir/provenance.js";
import { allQuestions } from "../questions.js";
import { Refused } from "../refused.js";
import { loadLogs } from "../spec/decisions.js";
import { loadConventions } from "../spec/conventions.js";
import { loadTranscript } from "../spec/interview.js";
import { asArray, type Obj } from "../util.js";
import type { Workspace } from "../workspace.js";

/**
 * S2-04 (P-A): what the green-light packet says was clarified during iteration, and where each answer came from; what no judge
 * read; and the refusal to stage it while a question is open. Nothing here says when: the packet's hash is what a person approves.
 */

/** Where an answer came from. */
export type Provenance =
  | { kind: "person" }
  | { kind: "brief"; ref: string }
  | { kind: "rule"; ref: string }
  | { kind: "convention"; ref: string }
  | { kind: "decision"; ref: string }
  | { kind: "pack" }
  | { kind: "program" }
  | { kind: "default" };

/** One thing clarified during the flow: who asked, what, the answer, and where the answer came from. */
export interface Clarified {
  by: string;
  question: string;
  answer: string;
  provenance: Provenance;
  /** The finding, question or turn it was, by ID: the packet's references. */
  ref: string;
}

/** What no judge read in a file the green light freezes (J-3, J-6): its elements with no origin, and a composition whole. */
export interface Unread {
  ir: string;
  composition: boolean;
  noOrigin: string[];
}

/**
 * Where a person's "answered by …" points: a team rule, the decision log, the brief, a pack, a convention; else the person's own
 * word. The first that applies, in that order.
 */
export function provenanceOf(reason: string): Provenance {
  const rule = /\bTR-\d+\b/.exec(reason);
  if (rule) return { kind: "rule", ref: rule[0] };
  const decision = /\bD-\d+\b/.exec(reason);
  if (decision) return { kind: "decision", ref: decision[0] };
  const statement = /\b[RGNX]-\d+\b/.exec(reason);
  if (statement) return { kind: "brief", ref: statement[0] };
  const convention = /\bC-\d+\b/.exec(reason);
  if (convention) return { kind: "convention", ref: convention[0] };
  if (/\bpack\b/i.test(reason)) return { kind: "pack" };
  return { kind: "person" };
}

/** The flow's drafts: the IRs it changes that are not frozen. */
function drafts(c: ChangeRecord, ws: Workspace): string[] {
  return irsOf(c).filter((x) => ws.file(x) !== undefined && ws.file(x)!.data["status"] !== "frozen");
}

/** What was clarified during the flow, in the order a person met it: the interview, the flow's questions, the logged answers, the judges. */
export function clarifiedOf(root: string, c: ChangeRecord, ws: Workspace, now: Date): Clarified[] {
  const out: Clarified[] = [];

  // The interview: each question of the interviewer and the developer's answer that follows it.
  if ((c.entry === "interview" || c.entry === "interview-delta") && (c.transcript ?? c.brief)) {
    const transcript = loadTranscript(root, (c.transcript ?? c.brief)!);
    const turns = asArray<Obj>(transcript?.turns);
    for (let i = 0; i < turns.length - 1; i++) {
      const [asked, answered] = [turns[i]!, turns[i + 1]!];
      if (asked["by"] === "interviewer" && answered["by"] === "developer") out.push({ by: "interviewer", question: String(asked["text"]), answer: String(answered["text"]), provenance: { kind: "person" }, ref: `turn ${answered["n"]}` });
    }
  }

  // The flow's own questions: the reader's, a divergence's, an exception's.
  for (const q of c.questions) if (q.answer !== undefined) out.push({ by: q.by, question: q.question, answer: q.answer, provenance: { kind: "person" }, ref: q.id });

  // The brief's and the reviser's questions on what the flow writes, answered in the decision log (or taken as a default).
  const mine = new Set(drafts(c, ws));
  const entries = new Map(loadLogs(root).flatMap((log) => log.entries.map((e) => [String(e["id"]), e] as const)));
  const conventions = loadConventions(root).entries;
  for (const q of allQuestions(root, now, ws)) {
    const ours = (q.subject.kind === "brief" && q.subject.id === c.brief) || (q.subject.kind === "ir" && mine.has(q.subject.id));
    if (!ours || (q.status !== "closed" && q.status !== "assumed")) continue;
    const entry = q.answer ? entries.get(q.answer) : undefined;
    const convention = q.answer ? conventions.find((x) => String(x["from"]).endsWith(`#${q.answer}`)) : undefined;
    const provenance: Provenance = q.status === "assumed" ? { kind: "default" } : convention ? { kind: "convention", ref: String(convention["id"]) } : q.answer ? { kind: "decision", ref: q.answer } : { kind: "person" };
    out.push({ by: q.subject.kind === "brief" ? "brief" : "reviser", question: q.question, answer: String(entry?.["decision"] ?? q.default), provenance, ref: q.id });
  }

  // The judges' questions on the drafts a person answered: kept as the IR says, or changed (0160, S2-02).
  for (const ir of [...mine].sort()) {
    for (const f of loadFindings(root, "G2", ir).filter((x) => (x.question || x.ask) && (x.status === "dismissed" || x.status === "upheld"))) {
      const decided = f.rounds.filter((r) => r.by === "human").at(-1);
      const reason = decided?.evidence ?? "";
      const kept = f.status === "dismissed";
      out.push({ by: f.question ? "probe" : f.layer, question: f.message, answer: kept ? `The IR stays as it is: ${reason}` : `The IR changes: ${reason}`, provenance: kept ? provenanceOf(reason) : { kind: "person" }, ref: f.id });
    }
  }
  return out;
}

/** What no judge read in the files the green light freezes: the elements with no origin, and a composition, which no judge reads. */
export function unreadOf(ws: Workspace, irs: readonly string[]): Unread[] {
  return irs.flatMap((ir) => {
    const file = ws.file(ir);
    if (!file) return [];
    const traced = new Set(sourcedElements(file).map((s) => s.id));
    const noOrigin = [...elementIds(file)].filter((id) => !traced.has(id)).sort();
    const composition = file.kind === "composition";
    return composition || noOrigin.length > 0 ? [{ ir, composition, noOrigin }] : [];
  });
}

/** What is still open on the flow: a question of the brief or the reviser, a judge's question, a question of the flow itself. */
export function openOf(root: string, c: ChangeRecord, ws: Workspace, now: Date): string[] {
  const mine = new Set(drafts(c, ws));
  const asked = allQuestions(root, now, ws).filter((q) => ((q.subject.kind === "brief" && q.subject.id === c.brief) || (q.subject.kind === "ir" && mine.has(q.subject.id))) && (q.status === "open" || q.status === "parked")).map((q) => q.id);
  const judged = [...mine].sort().flatMap((ir) => waitingOnPerson(loadFindings(root, "G2", ir)).map((f: Finding) => f.id));
  const flow = c.questions.filter((q) => q.answer === undefined).map((q) => q.id);
  return [...asked, ...judged, ...flow];
}

/** The green light is never proposed with an open question (S2-04): staging it refuses, and says which. */
export function refuseOpen(root: string, c: ChangeRecord, ws: Workspace, now: Date): void {
  const open = openOf(root, c, ws, now);
  if (open.length > 0) throw new Refused("packet/open-question", `${c.id} has ${open.length} open question(s), and the green light is never staged with one: ${open.join(", ")}`);
}
