import { Refused } from "../refused.js";
import { tempFolder } from "../random.js";
import { cpSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { signAnswer } from "../answers.js";
import { bumpIr, revertDraft } from "../gates/freeze.js";
import type { Exec } from "../generate/adapter.js";
import { runScenarios } from "../interpreter/run.js";
import { applyAndRecord, apply, record } from "../ir/operations.js";
import type { ModelRunner } from "../model/runner.js";
import { lintPacket } from "../packets/lint.js";
import { behaviorPacket } from "../packets/behavior.js";
import { Words } from "../packets/words.js";
import { appendDecision, loadLog } from "../spec/decisions.js";
import { proposeScenarios, scenarioHash } from "../spec/scenarios.js";
import { conventionsHash } from "../spec/conventions.js";
import { writeText } from "../store.js";
import { asArray, hashOf, type Obj } from "../util.js";
import { Workspace, type IrFile } from "../workspace.js";
import { changeLimits, holderOf, irsOf, recordText, saveChangeFrom, filesOfDiff, irsOfFiles, loadChange, nextChangeId, questionsAsked, saveChange, settled, writeDiff, type ChangeQuestion, type ChangeRecord, type Round } from "./change.js";
import { runOnCode } from "./code.js";
import { ANSWERS, DEFAULT_ANSWER, divergencesOf, groupDivergences, type GroupAnswer } from "./divergence.js";
import { readerTexts } from "./reader.js";
import { guard } from "../change/base.js";
import { runHash, runsOf, sharedRun, withoutCitations } from "./text.js";
import { refuseIfChanged, releaseFiles } from "./hold.js";
import { refuseUnseen, storePacket } from "../change/packets.js";
import { answerFailure } from "../change/failure.js";
import { answerEvaluator } from "../change/ready.js";
import { answerCrossPlatform } from "./crossplatform.js";

/**
 * The loop of plan 2.4, step by step: each function is one step a command takes, and the record says where the change is.
 * Open, read, answer, intent, scenarios (with C1), Behavior (signed, which locks the new scenarios), revise, check (C2, C3 and
 * the differential), divergences answered; out at `ready`, `neutral`, or an exception packet past the limits.
 */

export class IntentCopied extends Error {}
export class ChangeStopped extends Error {}

const now_ = (d: Date) => d.toISOString();


export interface OpenInput {
  target: string;
  diff: string;
  /** The intent the change came with: E1's one-line intent, or nothing. */
  given?: string;
  /** The blind arm of E1 (4.2, a): the reader does not see the diff. */
  blind?: boolean;
  /** The IR to backport into, when the files belong to more than one. */
  ir?: string;
  id?: string;
}

export function openChange(root: string, input: OpenInput, now: Date): ChangeRecord {
  const ws = Workspace.load(root);
  const pack = ws.packs.get(input.target);
  if (!pack) throw new Error(`there is no pack for the target ${input.target}`);
  const base = (pack.manifest["root"] as string | undefined) ?? `generated/${input.target}`;
  const files = filesOfDiff(input.diff, base);
  if (files.length === 0) throw new Error("the diff changes no file");
  const irs = irsOfFiles(ws, input.target, files);
  const features = irs.filter((id) => ws.file(id)?.kind === "feature");
  const ir = input.ir ?? features[0] ?? irs[0];
  if (!ir) throw new Error(`no file of the diff is a unit of the target ${input.target}: ${files.join(", ")}`);
  const file = ws.file(ir)!;
  if (file.data["status"] !== "frozen") throw new Error(`${ir} ${file.version} is a draft: a change starts from a frozen version`);
  const holder = holderOf(root, ir);
  if (holder) throw new Error(`${ir} has a change open already (${holder.id}, ${holder.status})`);
  const change: ChangeRecord = {
    id: input.id ?? nextChangeId(root),
    target: input.target,
    ir,
    from: file.version,
    opened: now_(now),
    arm: input.blind ? "blind" : "reader",
    ...(input.given !== undefined ? { given: input.given } : {}),
    files,
    status: "open",
    reads: [],
    questions: [],
    rounds: [],
  };
  writeDiff(root, change.id, input.diff);
  // Out of the loop's reach in M8: a change whose code is not a feature's (study question 10).
  if (file.kind !== "feature" || features.length > 1) {
    const reasons = [file.kind !== "feature" ? `The code changed is not a feature's: it is of a ${file.kind}, which the loop does not backport yet.` : `The code changed belongs to ${features.length} features; a change backports into one.`];
    saveChange(root, exceptional(ws, change, reasons));
    return loadChange(root, change.id);
  }
  saveChange(root, change);
  return change;
}

/** A person answers one of the reader's questions. The answer stays in the record: the authors never read it (study question 3). */
export function answerQuestion(root: string, id: string, questionId: string, answer: string, now: Date): ChangeQuestion {
  const change = guard(root, id);
  const q = change.questions.find((x) => x.id === questionId);
  if (!q) throw new Error(`${id} has no question ${questionId}`);
  if (q.by !== "reader" && q.by !== "failure" && q.by !== "evaluator" && q.by !== "crossplatform") throw new Error(`${questionId} is a divergence: answer it with "change resolve"`);
  if (answer.trim() === "") throw new Error("an answer is not empty");
  // On a question the engine proposes an answer to, "default" takes it.
  if ((q.by === "failure" || q.by === "evaluator") && answer.trim() === "default") answer = q.default;
  settled(change);
  // What failed after the green light, or what the evaluator could not confirm: the answer says what changes (S2-05, S2-06).
  if (q.by === "failure") answerFailure(root, change, q, answer, now);
  if (q.by === "evaluator") answerEvaluator(root, change, q, answer, now);
  if (q.by === "crossplatform") answerCrossPlatform(root, change, q, answer, now);
  q.answer = answer;
  q.answeredAt = now_(now);
  saveChange(root, change);
  return q;
}

/** The reader's runs of words, by hash: what an intent may not copy (2.4 step 2). */
function readerRuns(change: ChangeRecord): Set<string> {
  return new Set([...change.reads.flatMap((r) => r.withheld), ...readerTexts(change).flatMap((t) => runsOf(t)).map(runHash)]);
}

/** Why an intent is refused: a run of eight words or more of the reader's, outside a quotation of a question it asked. */
export function copiedRun(change: ChangeRecord, text: string): string | undefined {
  const questions = change.questions.filter((q) => q.by === "reader").map((q) => q.question);
  return sharedRun(withoutCitations(text, questions), readerRuns(change));
}

/** The intent as the authors read it: a quotation of the reader's question replaced by a marker (study question 1). */
export function authorsIntent(change: ChangeRecord, text: string): string {
  return withoutCitations(text, change.questions.filter((q) => q.by === "reader").map((q) => q.question), " [the question] ").replace(/\s+/g, " ").trim();
}

/**
 * The person's intent in their own words, or its extension in a later round. Refused when it copies the reader; accepted, it
 * is a signed decision of the IR's log (the origin of the scenarios) and a new round starts.
 */
export function setIntent(root: string, id: string, text: string, options: { neutral?: boolean; key?: string }, now: Date): ChangeRecord {
  const change = guard(root, id);
  // A round whose scenario writer told nothing apart leaves the IR frozen at behavior: the person says the intent again (S1-11).
  const stalled = change.status === "behavior" && Workspace.load(root).file(change.ir)?.data["status"] === "frozen";
  if (!["open", "intent"].includes(change.status) && !stalled) throw new Error(`${id} is ${change.status}: the intent is written when the change opens, or when a divergence asks for more`);
  if (text.trim() === "") throw new Error("an intent is not empty");
  const run = copiedRun(change, text);
  if (run) throw new IntentCopied(`intent/copied: the intent repeats the diff reader's words ("${run}"); say it in your own words, or quote the question you answer`);
  settled(change);
  const ws = Workspace.load(root);
  const limits = changeLimits(ws);
  if (change.rounds.length >= limits.rounds) {
    saveChange(root, exceptional(ws, change, [`The change has had ${change.rounds.length} rounds, the most the loop takes (2.4).`]));
    throw new ChangeStopped(`${id} has had ${change.rounds.length} rounds: an exception packet waits for a person`);
  }
  const file = ws.file(change.ir)!;
  const authors = authorsIntent(change, text);
  const entry = { decision: change.rounds.length === 0 ? `The intent of the change ${id}: ${authors}` : `The intent of the change ${id}, extended: ${authors}`, source: "spec", side: "spec", change: id };
  // The act writes the decision, then the record. Cut between the two (S1-00) and given again, it finds its decision as the last
  // of the log, for this change, in these words, and named nowhere in the record yet: it uses it instead of writing a second one.
  // A later round in the same words is not taken for it: the record names that round's decision already.
  const log = String(file.data["log"]);
  const left = loadLog(root, log)?.entries.at(-1);
  const decision =
    left && left["change"] === id && left["decision"] === entry.decision && left["id"] !== change.intent?.decision
      ? String(left["id"])
      : appendDecision(root, log, signAnswer(root, entry, options.key, now), now);
  change.intent = { text: change.intent ? `${change.intent.text}\n${text}` : text, decision, neutral: options.neutral === true, at: now_(now) };
  change.rounds.push({ n: change.rounds.length + 1, intent: authors, proposals: 0, added: [], dropped: [], refused: [], revisions: 0, groups: [] });
  change.status = options.neutral ? "behavior" : "intent";
  saveChange(root, change);
  return change;
}

/** The intent of every round so far, as the authors read it. */
const intentSoFar = (change: ChangeRecord): string => change.rounds.map((r) => r.intent).join(" ");

/** The draft of the change's IR, or the frozen version when no scenario has opened one. */
function irOf(ws: Workspace, change: ChangeRecord): IrFile {
  return ws.file(change.ir)!;
}

/**
 * C1 in the interpreter (4.3): a new scenario runs on the last frozen version; it discriminates when an expectation fails there,
 * or when it cannot run for vocabulary the frozen version lacks.
 */
export function discriminates(ws: Workspace, frozen: IrFile, scenario: Obj): boolean {
  try {
    const [result] = runScenarios(ws, { ...frozen, data: { ...frozen.data, scenarios: [scenario] } });
    return !result || !result.ok;
  } catch {
    return true;
  }
}

/**
 * Step 3 with C1: the scenario writer proposes from the intent in a copy of the project; a program keeps the scenarios that
 * discriminate and adds them to the draft of the IR, opening a minor version if there is none. A scenario that passes on the
 * last frozen version is `scenario/not-discriminating` and is left out (study question 2).
 */
export async function proposeForChange(runner: ModelRunner, root: string, id: string, now: Date): Promise<{ added: string[]; dropped: string[]; refused: string[]; status: string }> {
  const change = guard(root, id);
  const seen = recordText(root, id);
  if (change.status !== "intent") throw new Error(`${id} is ${change.status}: scenarios are proposed after the intent`);
  const ws = Workspace.load(root);
  const limits = changeLimits(ws);
  const proposals = change.rounds.reduce((n, r) => n + r.proposals, 0);
  if (proposals >= limits.proposals) {
    saveChange(root, exceptional(ws, change, [`The scenario writer was called ${proposals} times, the most a change has (6.2).`]));
    throw new ChangeStopped(`${id}: an exception packet waits for a person`);
  }
  const round = change.rounds.at(-1)!;
  const current = irOf(ws, change);
  const frozen = current.data["status"] === "frozen" ? current : ws.previousFrozen(current.id, current.version)!;
  // The writer works on a copy: what does not discriminate never touches the project's draft.
  const copy = tempFolder(join(tmpdir(), "sherpa-propose-"));
  let result: Awaited<ReturnType<typeof proposeScenarios>>;
  let proposed: Obj[] = [];
  try {
    cpSync(root, copy, { recursive: true, filter: (from) => !/\/(\.git|\.sherpa\/cache|\.sherpa\/runs|generated|native|\.build|build|\.gradle)$/.test(from) });
    if (current.data["status"] === "frozen") bumpIr(copy, change.ir, "minor");
    result = await proposeScenarios(runner, copy, change.ir, { intent: intentSoFar(change), now });
    const after = Workspace.load(copy).file(change.ir)!;
    proposed = asArray<Obj>(after.data["scenarios"]).filter((s) => result.added.includes(s["id"]));
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
  round.proposals += 1;
  round.refused.push(...result.refused);
  const kept = proposed.filter((s) => discriminates(ws, frozen, s));
  const dropped = proposed.filter((s) => !kept.includes(s)).map((s) => s["id"] as string);
  round.dropped.push(...dropped);
  if (kept.length > 0) {
    if (current.data["status"] === "frozen") bumpIr(root, change.ir, "minor");
    const draft = Workspace.load(root).file(change.ir)!;
    const op = { kind: "set" as const, by: "scenario" as const, set: [{ path: ["scenarios"], value: [...asArray<Obj>(draft.data["scenarios"]), ...kept] }] };
    const before = draft.source.text;
    const text = apply(before, op)!;
    record(root, draft.path, before, text, op, { role: "scenarioWriter", run: runner.runId, at: now, conventions: conventionsHash(root) });
    writeText(join(root, draft.path), text);
    round.added.push(...kept.map((s) => s["id"] as string));
  }
  // Nothing new discriminates: the code may change nothing a user sees; the check decides (behavior-neutral) or asks.
  change.status = round.added.length > 0 ? "scenarios" : "behavior";
  saveChangeFrom(root, seen, change);
  // The Behavior packet the new scenarios make is kept, by its hash, with the flow (S1-12).
  if (kept.length > 0) {
    const packet = behaviorOf(root, id);
    storePacket(root, id, packet.hash, packet.text, { scenarios: packet.scenarios });
  }
  return { added: kept.map((s) => s["id"] as string), dropped, refused: result.refused, status: change.status };
}

/** The packet a person signs for Behavior (R8): the intent in their words and the new scenarios told in words. */
/** Reads only (S1-03): a base that moved is recorded by the write that signs, not by showing the packet. */
export function behaviorOf(root: string, id: string): { text: string; hash: string; scenarios: string[]; problems: string[] } {
  const change = loadChange(root, id);
  const round = change.rounds.at(-1);
  if (!round || round.added.length === 0) throw new Error(`${id} has no new scenario to sign`);
  const ws = Workspace.load(root);
  const file = ws.file(change.ir)!;
  const packet = behaviorPacket(ws, file, { assumptions: [], findings: [], highRisk: false });
  const scenarios = asArray<Obj>(file.data["scenarios"]).filter((s) => round.added.includes(s["id"]));
  const told = packet.scenarios.filter((s) => s.status === "new" && scenarios.some((x) => String(x["title"]) === s.title));
  const lines = [`# What the change ${id} does, round ${round.n}`, "", `**What you intend.** ${change.intent?.text.split("\n").at(-1) ?? ""}`, "", "## Scenarios", ""];
  for (const s of told) lines.push(`### ${s.title}`, "", ...s.story.map((l) => `- ${l}`), "");
  const text = lines.join("\n");
  const hash = hashOf({ change: id, round: round.n, intent: round.intent, scenarios: scenarios.map((s) => ({ id: s["id"], hash: scenarioHash(s) })) });
  const problems = lintPacket(text, new Words(ws, file).ids).map((p) => `line ${p.line}: ${p.what} ${p.text}`);
  return { text, hash, scenarios: scenarios.map((s) => s["id"] as string), problems };
}

/**
 * Step 4: the person signs the Behavior packet they were shown, by its hash. The signature locks the new scenarios in the
 * draft: a revise that changes one fails G2 layer 1 with `scenario/locked`.
 */
export function signBehavior(root: string, id: string, hash: string, key: string | undefined, now: Date): Round {
  const change = guard(root, id);
  if (change.status !== "scenarios") throw new Error(`${id} is ${change.status}: Behavior is signed once its scenarios are proposed`);
  refuseUnseen(root, id, hash);
  const shown = behaviorOf(root, id);
  if (shown.hash !== hash) throw new Refused("packet/stale", `packet/stale: the Behavior packet of ${id} is ${shown.hash}, not ${hash}: what you were shown is not what it is now`);
  const signed = signAnswer(root, { change: id, round: change.rounds.length, packet: hash, scenarios: shown.scenarios }, key, now);
  const ws = Workspace.load(root);
  const file = ws.file(change.ir)!;
  const all = asArray<Obj>(file.data["scenarios"]);
  const set = all.flatMap((s, i) => (shown.scenarios.includes(s["id"]) ? [{ path: ["scenarios", i, "lock"], value: scenarioHash(s) }] : []));
  writeText(join(root, file.path), applyAndRecord(root, file.path, { kind: "set", by: "scenario", set }, { at: now }));
  const round = change.rounds.at(-1)!;
  round.behavior = { hash, by: signed["by"], at: signed["at"], ...(signed["author"] ? { author: signed["author"] as string } : {}), signer: signed["signer"], signature: signed["signature"], scenarios: shown.scenarios };
  change.status = "behavior";
  saveChange(root, change);
  return round;
}

/** Refuses a revision past the limit (6.2: four in a change), which opens an exception packet; counts nothing. */
export function refuseRevisionPastLimit(root: string, id: string): void {
  const change = guard(root, id);
  if (!["behavior", "revised", "diverged", "disagree"].includes(change.status)) throw new Error(`${id} is ${change.status}: the draft is revised after Behavior is signed`);
  const ws = Workspace.load(root);
  const revisions = change.rounds.reduce((n, r) => n + r.revisions, 0);
  if (revisions >= changeLimits(ws).revisions) {
    saveChange(root, exceptional(ws, change, [`The reviser was called ${revisions} times, the most a change has (6.2).`]));
    throw new ChangeStopped(`${id}: an exception packet waits for a person`);
  }
}

/**
 * Counts a revision of the draft once the reviser did its work (S1-00): a reviser stopped before it is not counted, and the
 * flow does not go on to Verify on a draft nobody revised.
 */
export function countRevision(root: string, id: string): void {
  const change = loadChange(root, id);
  change.rounds.at(-1)!.revisions += 1;
  change.status = "revised";
  saveChange(root, change);
}

/**
 * Steps 5–6: C1 again, C2, C3 and the differential on the code, then the divergences grouped into questions. The exit:
 * `ready` (nothing open, C2 and C3 hold), `neutral` (no draft, and the frozen IR holds on the code), `disagree` (a new
 * scenario fails on the code: nothing is forced), `diverged` (the walks or the old scenarios), or an exception packet.
 */
export async function checkChange(root: string, id: string, exec: Exec | undefined, now: () => Date): Promise<ChangeRecord> {
  const change = guard(root, id);
  const seen = recordText(root, id);
  if (!["behavior", "revised", "diverged", "disagree"].includes(change.status)) throw new Error(`${id} is ${change.status}: the code is checked after Behavior is signed or the draft revised`);
  refuseIfChanged(root, change);
  const ws = Workspace.load(root);
  const file = irOf(ws, change);
  const round = change.rounds.at(-1)!;
  const draft = file.data["status"] !== "frozen";
  const frozen = draft ? ws.previousFrozen(file.id, file.version)! : file;
  const added = new Set(change.rounds.flatMap((r) => r.added));
  const fresh = asArray<Obj>(file.data["scenarios"]).filter((s) => added.has(s["id"]));
  const c1 = { discriminating: fresh.filter((s) => discriminates(ws, frozen, s)).map((s) => s["id"] as string), notDiscriminating: fresh.filter((s) => !discriminates(ws, frozen, s)).map((s) => s["id"] as string) };
  // The draft must pass its own scenarios first: the reviser's work, not the code's.
  const own = draft ? runScenarios(ws, file).filter((r) => !r.ok) : [];
  if (own.length > 0) throw new Error(`the draft of ${file.id} does not pass its scenarios yet (${own.map((r) => r.id).join(", ")}): revise it first`);
  const run = await runOnCode(root, change.target, change.ir, exec, now);
  const divergences = divergencesOf(run.steps);
  const failing = new Set(divergences.map((d) => d.scenario));
  const failedTests = new Set(run.check.tests.filter((t) => !t.passed).map((t) => t.name.replace(/^test_/, "")));
  const ids = run.scenarios;
  const split = (list: string[]) => ({ passed: list.filter((s) => !failing.has(s) && !failedTests.has(s)), failed: list.filter((s) => failing.has(s) || failedTests.has(s)) });
  round.check = {
    at: now_(now()),
    c1,
    c2: split(ids.filter((s) => added.has(s))),
    c3: split(ids.filter((s) => !added.has(s))),
    walks: { passed: run.walks.filter((w) => !failing.has(w)).length, failed: run.walks.filter((w) => failing.has(w)) },
    ...(run.check.stage === "build" ? { stage: "build", problems: run.check.problems.slice(0, 20).map((p) => `${p.file ?? ""}${p.line ? `:${p.line}` : ""} ${p.message}`.trim()) } : {}),
    machineMs: run.machineMs,
  };
  // Groups closed in an earlier round by "the intent holds" or "only on this platform" stay closed.
  const closed = new Set(change.rounds.flatMap((r) => r.groups.filter((g) => g.status === "intent" || g.status === "platform").map((g) => g.cause)));
  const groups = groupDivergences(divergences, new Words(ws, file)).filter((g) => !closed.has(g.cause));
  round.groups = groups;
  for (const g of groups) change.questions.push({ id: `Q${change.questions.length + 1}`, by: "divergence", question: g.question, options: Object.values(ANSWERS), default: ANSWERS[DEFAULT_ANSWER], group: g.cause });
  if (run.check.stage === "build") change.status = "disagree";
  else if (groups.length === 0) change.status = draft ? "ready" : "neutral";
  else change.status = round.check.c2.failed.length > 0 ? "disagree" : "diverged";
  if (change.status === "neutral") change.outcome = "behavior-neutral: the frozen IR holds on the code, and no IR operation was made";
  if (change.status === "ready") change.outcome = "ready: the draft goes to G2 and freeze";
  const limits = changeLimits(ws);
  const asked = questionsAsked(root, change);
  saveChangeFrom(root, seen, change);
  if (asked > limits.questions) {
    saveChange(root, exceptional(ws, loadChange(root, id), [`${asked} questions were asked in this change, more than the ${limits.questions} the loop takes (2.4).`]));
    return loadChange(root, id);
  }
  return change;
}

/** Step 6: a person answers a divergence question. "code" asks for more intent (a new round); the others close the group. */
export function resolveGroup(root: string, id: string, questionId: string, answer: GroupAnswer, now: Date): ChangeRecord {
  const change = guard(root, id);
  const q = change.questions.find((x) => x.id === questionId && x.by === "divergence");
  if (!q) throw new Error(`${id} has no divergence question ${questionId}`);
  if (!(answer in ANSWERS)) throw new Error(`a divergence is answered code, intent or platform; got ${answer}`);
  const round = change.rounds.at(-1)!;
  const group = round.groups.find((g) => g.cause === q.group);
  if (!group || group.status !== "open") throw new Error(`${questionId} is not open`);
  group.status = answer;
  q.answer = ANSWERS[answer];
  q.answeredAt = now_(now);
  if (round.groups.every((g) => g.status !== "open")) {
    if (round.groups.some((g) => g.status === "code")) change.status = "intent";
    else if (change.status === "diverged" || change.status === "disagree") {
      change.status = round.check?.stage === "build" ? "disagree" : "ready";
      if (change.status === "ready") change.outcome = `ready: ${round.groups.filter((g) => g.status === "intent").length} code bug(s) for the expert, ${round.groups.filter((g) => g.status === "platform").length} platform point(s) for a hook or a variance`;
    }
  }
  saveChange(root, change);
  return change;
}

/** The exception packet of a change (2.4 step 7), in words: why a person decides, what is open, the options and the default. */
export function exceptional(ws: Workspace, change: ChangeRecord, reasons: string[]): ChangeRecord {
  const file = ws.file(change.ir);
  const open = change.questions.filter((q) => !q.answer);
  const lines = [
    `# The change ${change.id} needs a person`,
    "",
    "## Why",
    "",
    ...reasons.map((r) => `- ${r}`),
    "",
    "## What is open",
    "",
    ...(open.length > 0 ? open.map((q) => `- ${q.question} If nobody answers: ${q.default}`) : ["Nothing."]),
    "",
    "## What you can decide",
    "",
    "- Freeze the draft as it is: every open divergence becomes a bug of the code, for the expert.",
    "- Close the change with no patch of the specification.",
    "- Park it: it leaves the active queue and nothing is frozen.",
    "",
    "If nobody decides, nothing is frozen and the change stays open.",
    "",
  ];
  const packet = lines.join("\n");
  const ids = file ? new Words(ws, file).ids : [];
  if (lintPacket(packet, ids).length > 0) throw new Error(`the exception packet of ${change.id} is not in words: ${JSON.stringify(lintPacket(packet, ids)[0])}`);
  return { ...change, status: "exception", exception: { reasons, packet, hash: hashOf(packet) } };
}

/** An owner decides an exception packet, signed: freeze the draft as it is, close with no patch, or park. */
export function decideException(root: string, id: string, choice: "freeze" | "close" | "park", key: string | undefined, now: Date): ChangeRecord {
  const change = guard(root, id);
  if (change.status !== "exception" || !change.exception) throw new Error(`${id} has no exception packet waiting`);
  const signed = signAnswer(root, { change: id, packet: change.exception.hash, choice }, key, now);
  change.exception.decided = { choice, by: signed["by"], at: signed["at"] };
  // Freeze tells the truth (S1-06, C-6): with no draft there is nothing to freeze, and the edit is a neutral one (kept on this
  // platform or set aside, as the person chooses at the Result); a draft of a spec flow goes through Verify again.
  const draft = Workspace.load(root).file(change.ir)?.data["status"] !== "frozen" && Workspace.load(root).file(change.ir) !== undefined;
  const spec = change.mode === "spec" || change.mode === "create";
  change.status = choice === "close" ? "closed" : choice === "park" ? "parked" : !draft ? "neutral" : spec ? "revised" : "ready";
  if (choice === "freeze" && draft && spec) delete change.verify;
  // Close takes the flow's drafts back to their last frozen version and lets go of its files (S1-14, OD-15). Park keeps both:
  // the flow holds them until it is resumed (flow.resume) or closed.
  const reverted = choice === "close" ? irsOf(change).map((ir) => revertDraft(root, ir, now)) : [];
  if (choice === "close") releaseFiles(root, change);
  if (choice === "park") change.before = "exception";
  const back = reverted.filter((r) => r.to).map((r) => `${r.ir} is back to ${r.to}`);
  const kept = reverted.flatMap((r) => (r.kept ? [r.kept] : []));
  change.outcome =
    choice === "close" ? `closed with no patch by a person's decision${back.length > 0 ? `; ${back.join("; ")}` : ""}${kept.length > 0 ? `; ${kept.join("; ")}` : ""}`
    : choice === "park" ? "parked by a person's decision: the flow keeps its drafts and files until it is resumed (flow resume) or closed"
    : change.status === "neutral" ? "neutral by a person's decision on the exception packet: there is no draft; the Result keeps the edit on this platform or sets it aside"
    : change.status === "revised" ? "the draft goes through Verify again by a person's decision on the exception packet"
    : "ready by a person's decision on the exception packet";
  for (const g of change.rounds.at(-1)?.groups ?? []) if (g.status === "open" && choice === "freeze") g.status = "intent";
  saveChange(root, change);
  return change;
}

export { DEFAULT_ANSWER };
