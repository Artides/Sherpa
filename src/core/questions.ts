import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { loadApprovers } from "./approvers.js";
import { loadApprovals } from "./gates/approvals.js";
import { loadSettings, settingsDir } from "./signing.js";
import { closedQuestions, loadBrief } from "./spec/brief.js";
import { answerRoles, signAnswer } from "./answers.js";
import { appendDecision, loadLogs } from "./spec/decisions.js";
import { asArray, sha256, type Obj } from "./util.js";
import { Workspace } from "./workspace.js";

/**
 * The questions that wait for a person, from both places they are born: the open questions of a brief (the interview) and the
 * questions the reviser asks about an IR (`.sherpa/questions/<ir>.yaml`, 0048). Until the Change exists (M13), what waits on a
 * question is its subject: the IR file, or the brief (0053).
 */
export interface Question {
  /** Q-n for a question of a brief; the ID of the finding it was asked on for a question of the reviser. */
  id: string;
  subject: { kind: "brief" | "ir"; id: string };
  question: string;
  options?: string[];
  default: string;
  /** Who answers it, as written where it was born. */
  owner?: string;
  /** The default is never taken by time: a high-risk question, or one on a file a policy may never attest. */
  noDefault: boolean;
  /** When it was born, or reopened last; a question of a brief is born when the brief passes G1. */
  born?: string;
  due?: string;
  /** Past `changeWaitDays` with no answer, the subject is parked until someone reopens the question. */
  parksAt?: string;
  closesAt?: string;
  status: "open" | "closed" | "assumed" | "parked";
  /** The log entry that answered it. */
  answer?: string;
}

export class Waiting extends Error {
  constructor(
    readonly status: "waiting" | "parked",
    readonly subject: string,
    readonly questions: Question[],
  ) {
    super(
      status === "parked"
        ? `${subject} is parked: ${questions.map((q) => `${q.id} had no answer by ${day(q.parksAt!)}`).join("; ")}. "sherpa inbox reopen" lets it wait again`
        : `${subject} waits for a person: ${questions.map((q) => `${q.id} (${q.question}) is open${q.due ? `, due ${day(q.due)}` : ""}`).join("; ")}`,
    );
  }
}

const day = (iso: string) => iso.slice(0, 10);

/** Adds working days, Monday to Friday: a question born on Friday with 3 days is due on Wednesday. */
export function addWorkingDays(from: Date, days: number): Date {
  const d = new Date(from);
  let left = days;
  while (left > 0) {
    d.setUTCDate(d.getUTCDate() + 1);
    const wd = d.getUTCDay();
    if (wd !== 0 && wd !== 6) left--;
  }
  return d;
}

export function limitsOf(ws: Workspace): { questionDays: number; changeWaitDays: number } {
  const limits = (ws.config?.["limits"] as Obj | undefined) ?? {};
  return { questionDays: (limits["questionDays"] as number | undefined) ?? 3, changeWaitDays: (limits["changeWaitDays"] as number | undefined) ?? 10 };
}

/** Entries of the logs that reopen a question, by question ID: the latest date. */
function reopened(root: string, logNames: Set<string>): Map<string, string> {
  const out = new Map<string, string>();
  for (const log of loadLogs(root)) {
    if (!logNames.has(log.log)) continue;
    for (const e of log.entries) if (typeof e["reopens"] === "string") out.set(e["reopens"], (e["at"] as string | undefined) ?? `${e["date"]}T00:00:00.000Z`);
  }
  return out;
}

/** A file a policy may never attest: a major version, high risk, an L4 port (0051). Its questions never take their default. */
function neverAttested(ws: Workspace, id: string): boolean {
  const file = ws.file(id);
  if (!file) return false;
  const previous = ws.previousFrozen(file.id, file.version);
  const major = previous !== undefined && Number(file.version.split(".")[0]) > Number(previous.version.split(".")[0]);
  return major || file.kind === "port" || (file.data["risk"] as Obj | undefined)?.["level"] === "high";
}

function timed(q: Omit<Question, "due" | "parksAt" | "status">, limits: { questionDays: number; changeWaitDays: number }, now: Date, answered: boolean, assumable: boolean): Question {
  if (answered) return { ...q, status: "closed" };
  if (!q.born) return { ...q, status: "open" };
  const born = new Date(q.born);
  const due = addWorkingDays(born, limits.questionDays).toISOString();
  const parksAt = addWorkingDays(born, limits.changeWaitDays).toISOString();
  const status = now.toISOString() < due ? "open" : assumable && !q.noDefault ? "assumed" : now.toISOString() < parksAt ? "open" : "parked";
  return { ...q, due, parksAt, status };
}

/** Every question of the project, with its due date and status at `now`. */
export function allQuestions(root: string, now: Date, loaded?: Workspace): Question[] {
  // A caller that has the project loaded passes it: a read loads the project once (S0-07).
  const ws = loaded ?? Workspace.load(root);
  const limits = limitsOf(ws);
  const out: Question[] = [];
  const logs = loadLogs(root);

  // The questions of the briefs. Their gate (closesAt) stays the rule for the gates; time adds due, delegation and parking.
  for (const log of logs) {
    if (log.brief === undefined || log.log !== log.brief) continue;
    const brief = loadBrief(root, log.brief);
    if (!brief) continue;
    const closed = closedQuestions(root, brief.id);
    const opened = reopened(root, new Set([brief.id]));
    const approvedAt = loadApprovals(root)
      .filter((a) => a.gate === "G1" && a.artifact === brief.id)
      .map((a) => a.at)
      .sort()[0];
    for (const q of asArray<Obj>(brief.data["openQuestions"])) {
      const born = opened.get(q["id"]) ?? approvedAt;
      const answer = closed.get(q["id"]);
      out.push(
        timed(
          {
            id: q["id"],
            subject: { kind: "brief", id: brief.id },
            question: q["question"],
            default: q["default"],
            owner: q["owner"],
            noDefault: q["highRisk"] === true,
            ...(born ? { born } : {}),
            closesAt: q["closesAt"],
            ...(answer ? { answer: answer["id"] } : {}),
          },
          limits,
          now,
          answer !== undefined,
          // Nothing of a brief falls back to its default on its own: the gate it closes at decides (0019).
          false,
        ),
      );
    }
  }

  // The questions of the reviser, about an IR.
  const dir = join(root, ".sherpa", "questions");
  for (const file of ws.files) {
    const path = join(dir, `${file.id}.yaml`);
    if (!existsSync(path)) continue;
    const logName = file.data["log"] as string | undefined;
    // The reviser may ask again on a finding it asked about before: the n-th question on a finding is closed by the n-th answer to it (0059 §12).
    const answers = new Map<string, Obj[]>();
    for (const log of logs) if (log.log === logName) for (const e of log.entries) if (typeof e["closes"] === "string" && !isFindingDecision(e)) answers.set(e["closes"], [...(answers.get(e["closes"]) ?? []), e]);
    const asked = new Map<string, number>();
    const opened = reopened(root, new Set(logName ? [logName] : []));
    const never = neverAttested(ws, file.id);
    for (const q of asArray<Obj>(parse(readFileSync(path, "utf8")))) {
      const nth = asked.get(q["finding"]) ?? 0;
      asked.set(q["finding"], nth + 1);
      const answer = answers.get(q["finding"])?.[nth];
      out.push(
        timed(
          {
            id: q["finding"],
            subject: { kind: "ir", id: file.id },
            question: q["question"],
            options: asArray<string>(q["options"]),
            default: q["default"],
            noDefault: never,
            born: opened.get(q["finding"]) ?? q["at"],
            ...(answer ? { answer: answer["id"] } : {}),
          },
          limits,
          now,
          answer !== undefined,
          true,
        ),
      );
    }
  }
  return out;
}

/**
 * What a command on `subject` must wait for: an IR waits while a question about it is open, and is parked when one is parked or
 * when its brief has a parked question; a brief is parked when one of its questions is. Throws `Waiting`; the CLI exits with 3.
 */
export function checkWaiting(root: string, subject: string, now: Date): void {
  const ws = Workspace.load(root);
  const questions = allQuestions(root, now, ws);
  const file = ws.file(subject);
  const brief = file ? loadLogs(root).find((l) => l.log === file.data["log"])?.brief : subject;
  const mine = questions.filter((q) => (q.subject.kind === "ir" && q.subject.id === subject) || (q.subject.kind === "brief" && q.subject.id === brief));
  const parked = mine.filter((q) => q.status === "parked");
  if (parked.length > 0) throw new Waiting("parked", subject, parked);
  const open = mine.filter((q) => q.subject.kind === "ir" && q.status === "open");
  if (open.length > 0) throw new Waiting("waiting", subject, open);
}

/** The defaults taken by time, as assumptions of the subject's packet. */
export function assumedDefaults(root: string, irId: string, now: Date): { statement: string }[] {
  return allQuestions(root, now)
    .filter((q) => q.subject.kind === "ir" && q.subject.id === irId && q.status === "assumed")
    .map((q) => ({ statement: `Nobody answered by ${day(q.due!)} the question “${q.question}”, so its default is assumed: ${q.default.replace(/\.+$/, "")}.` }));
}

export interface InboxEntry {
  person: string;
  question: string;
  subject: string;
  text: string;
  due?: string;
  status: "open" | "parked";
  /** Listed for this person because the question is due and every owner may answer it. */
  delegated: boolean;
}

/** What waits for each person: a question for its owner, and once due for every owner of the approvers file too. */
export function inbox(root: string, now: Date, ws?: Workspace): InboxEntry[] {
  const approvers = loadApprovers(root);
  const owners = approvers.people.filter((p) => p.roles.includes("owner")).map((p) => p.id);
  const out: InboxEntry[] = [];
  for (const q of allQuestions(root, now, ws)) {
    if (q.status !== "open" && q.status !== "parked") continue;
    const named = approvers.people.find((p) => p.id === q.owner || p.name === q.owner)?.id;
    const due = q.due !== undefined && now.toISOString() >= q.due;
    // With no trusted approvers file there is nobody to resolve: the question is listed under its owner as written.
    const people = new Set<string>(named ? [named] : owners.length > 0 ? owners : [q.owner ?? "an owner"]);
    const base = { question: q.id, subject: q.subject.id, text: q.question, ...(q.due ? { due: q.due } : {}), status: q.status };
    for (const person of people) out.push({ person, ...base, delegated: false });
    if (due) for (const person of owners) if (!people.has(person)) out.push({ person, ...base, delegated: true });
  }
  return out.sort((a, b) => a.person.localeCompare(b.person) || (a.due ?? "~").localeCompare(b.due ?? "~"));
}

/**
 * Tells about what was born, fell due or was parked since the last time, by running `notify.command` of the user's settings
 * (never a file of the repository) once per event, with the event as JSON on its input. What was told is kept in the settings
 * directory, per project. With no command, nothing is told and nothing is marked as told.
 */
export function notify(root: string, now: Date): { command: string | null; events: Obj[]; failed: string[] } {
  const command = loadSettings().notify?.command;
  const state = join(settingsDir(), "notified", `${sha256(root).slice(7, 23)}.json`);
  const told = new Set<string>(existsSync(state) ? (JSON.parse(readFileSync(state, "utf8")) as string[]) : []);
  const events: Obj[] = [];
  for (const q of allQuestions(root, now)) {
    if (q.status !== "open" && q.status !== "parked") continue;
    const kinds = ["born", ...(q.due && now.toISOString() >= q.due ? ["due"] : []), ...(q.status === "parked" ? ["parked"] : [])];
    for (const kind of kinds) {
      const key = `${kind}:${q.subject.id}:${q.id}:${q.born ?? ""}`;
      if (told.has(key)) continue;
      const people = [...new Set(inbox(root, now).filter((e) => e.question === q.id && e.subject === q.subject.id).map((e) => e.person))];
      events.push({ key, event: kind, subject: q.subject.id, question: q.id, text: q.question, ...(q.due ? { due: q.due } : {}), people });
    }
  }
  if (!command) return { command: null, events, failed: [] };
  const failed: string[] = [];
  for (const e of events) {
    const run = spawnSync("sh", ["-c", command], { input: JSON.stringify(e), encoding: "utf8", env: { ...process.env, SHERPA_EVENT: String(e["event"]), SHERPA_SUBJECT: String(e["subject"]), SHERPA_QUESTION: String(e["question"]), SHERPA_TEXT: String(e["text"]) } });
    if (run.status === 0) told.add(e["key"] as string);
    else failed.push(e["key"] as string);
  }
  mkdirSync(join(settingsDir(), "notified"), { recursive: true });
  writeFileSync(state, JSON.stringify([...told].sort(), null, 2));
  return { command, events, failed };
}

/** The log a question's answers go to: the brief's own log, or the log the IR names. */
function logOf(ws: Workspace, q: Question): string {
  if (q.subject.kind === "brief") return q.subject.id;
  const log = ws.file(q.subject.id)?.data["log"] as string | undefined;
  if (!log) throw new Error(`${q.subject.id} names no decision log to record the answer in`);
  return log;
}

function find(root: string, subject: string, id: string, now: Date): Question {
  // Of several questions on one finding, the one still waiting; else the last.
  const all = allQuestions(root, now).filter((x) => x.subject.id === subject && x.id === id);
  const q = all.find((x) => x.status !== "closed") ?? all.at(-1);
  if (!q) throw new Error(`there is no question ${id} on ${subject}`);
  return q;
}

/** Answers a question the reviser asked about an IR: a signed entry of the IR's log that closes it, which the reviser reads next. */
export function closeIrQuestion(root: string, irId: string, id: string, how: { answer?: string; key: string }, now: Date): { decision: string } {
  const ws = Workspace.load(root);
  const q = find(root, irId, id, now);
  if (q.status === "closed") throw new Error(`${id} on ${irId} is already answered, by ${q.answer}`);
  if (how.answer === undefined && q.noDefault) throw new Error(`${id} is on a file a policy may never attest and cannot be closed with its default; give an answer`);
  const text = how.answer ?? q.default;
  const entry = signAnswer(root, { decision: `${q.question} ${how.answer === undefined ? "The default is taken" : "Answer"}: ${text}`, source: "gate", closes: id }, how.key, answerRoles(), now);
  return { decision: appendDecision(root, logOf(ws, q), entry, now) };
}

/** Lets a parked question wait again, from today: a signed entry of its log (`reopens`). */
export function reopenQuestion(root: string, subject: string, id: string, key: string, now: Date): { decision: string; due: string } {
  const ws = Workspace.load(root);
  const q = find(root, subject, id, now);
  if (q.status !== "parked") throw new Error(`${id} on ${subject} is ${q.status}; only a parked question is reopened`);
  const entry = signAnswer(root, { decision: `The question ${id} on ${subject} is reopened: it waits again for an answer.`, source: "gate", reopens: id }, key, answerRoles(), now);
  const decision = appendDecision(root, logOf(ws, q), entry, now);
  return { decision, due: addWorkingDays(now, limitsOf(ws).questionDays).toISOString() };
}

/** A person's decision on a finding (uphold or dismiss) also closes its ID; it is not an answer to a question of the reviser. */
export function isFindingDecision(entry: Obj): boolean {
  return /^The finding .+ on \S+ is (?:upheld|dismissed): /.test(String(entry["decision"] ?? ""));
}
