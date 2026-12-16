import { spawnSync } from "node:child_process";
import { tempFolder } from "./random.js";
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, isAbsolute, join, relative, resolve } from "node:path";
import { ENGINE_ROOT } from "./ir/validate.js";
import { parse } from "yaml";
import { hasErrors, type Diagnostic } from "./diagnostics.js";
import { POLICY, approvalHolds, greenLightLookup, loadApprovals, ratify } from "./gates/approvals.js";
import { briefConfirmed } from "./gates/confirmations.js";
import { answerFinding, decideFinding, loadFindings, type Finding } from "./gates/findings.js";
import { allQuestions, checkWaiting, closeIrQuestion, inbox, notify, reopenQuestion } from "./questions.js";
import { signAnswer } from "./answers.js";
import { proposeScenarios } from "./spec/scenarios.js";
import { loadVerdict, type Verdict } from "./policy.js";
import { approve, bumpIr, packetOf, runGate, writeViews } from "./gates/freeze.js";
import { actKey, loadSettings, saveSettings, settingsDir, signingKey } from "./signing.js";
import { apply as applyOperation, drafts, readLog, record as recordOperation, replay, type Operation, type Replayed } from "./ir/operations.js";
import { runScenarios } from "./interpreter/run.js";
import { mergeFindings, settle } from "./gates/findings.js";
import { operationOf, repairDraft, reviseIr, schemaAdded, type Patch } from "./spec/reviser.js";
import { deltaInterview, startDelta, writeIrDelta } from "./spec/delta.js";
import { approversDir, loadApprovers, signApprovers, type Person } from "./approvers.js";
import type { GateContext, GateResult } from "./gates/gate.js";
import { buildVectors } from "./interpreter/vectors.js";
import { rewriteOracle, type OracleKind, type OracleRewrite } from "./interpreter/oracle.js";
import { checkWorkspace } from "./ir/checks.js";
import { irHash } from "./ir/link.js";
import { writeLinks } from "./ir/link-write.js";
import type { Level } from "./ir/version.js";
import { metricsOf, runCostUsd } from "./metrics.js";
import { ModelRunner } from "./model/runner.js";
import type { Exec } from "./generate/adapter.js";
import { acceptEval, acceptedModels, changedSince, loadBaseline, loadCases, runEval, type EvalEngine, type EvalOptions } from "./eval/run.js";
import { inspectG2, irTextLanguage } from "./gates/g2.js";
import { driftOf, restoreDrift, type DriftEntry } from "./generate/drift.js";
import { cachePath, generate, type GenerateResult } from "./generate/implement.js";
import { planTarget } from "./generate/plan.js";
import { LOCK_FORMAT, bodyOf, readLock, summaryOf, type Lock } from "./generate/write.js";
import { providerResolver } from "./model/providers.js";
import { ScriptedProvider } from "./model/scripted.js";
import { renderPacket, type BehaviorPacket } from "./packets/behavior.js";
import type { Provider } from "./model/types.js";
import { graphProblems, ladderCount, projectDependencies, projectFile } from "./projections/graph.js";
import { toMermaid } from "./projections/mermaid.js";
import { closeQuestion, loadBrief, openQuestions } from "./spec/brief.js";
import { appendDecision } from "./spec/decisions.js";
import { interview } from "./spec/interview.js";
import { loadTranscript } from "./spec/interview.js";
import * as targets from "./targets.js";
import { appFacts, deliveryChoice, deliveryOf } from "./app.js";
import { librarySurface } from "./library.js";
import { defaultApp } from "./settings.js";
import { writeIr } from "./spec/writer.js";
import { Paths, listFiles, readLines, writeText, writeYaml } from "./store.js";
import { asArray, hashOf, sha256, type Obj, compareText } from "./util.js";
import { Workspace } from "./workspace.js";
import { adopt as adoptHand, cap as capHand, climb, declare as declareHand, decide as decideHand, handCounts, handList as listHand, handNotify, recordLadder, type Ladder, type LadderRung, type RungAnswer } from "./hand/hand.js";
import { viewVectors, type ViewVectors } from "./interpreter/views.js";
import { replayCheck, type ReplayCheck } from "./replay.js";
import { blockedRoles } from "./eval/run.js";
import { coldUnits, type ColdChoice } from "./generate/cold.js";
import { canaryCases, writeCanary, type Canary } from "./eval/canary.js";
import { loadG3Verdicts, type G3Verdict } from "./policy.js";
import { listChanges, loadChange, type ChangeRecord } from "./backport/change.js";
import { Refused } from "./refused.js";
import { ChangeStopped, answerQuestion, behaviorOf, checkChange, countRevision, refuseRevisionPastLimit, decideException, openChange, proposeForChange, resolveGroup, setIntent, signBehavior } from "./backport/loop.js";
import { readChange } from "./backport/reader.js";
import { proposeCrossPlatform } from "./backport/crossplatform.js";
import { checkExpectations, transcribe } from "./backport/table.js";
import { appendLine } from "./store.js";
import { allFindings, lastGates, readProjectFile, stampsOf, versionOfFile } from "./ide.js";
import { refsOf, renameElement } from "./ir/rename.js";
import { changesDir } from "./backport/change.js";
import { costOfChange, countChange, readyChange, startChange, verifyChange, type ChangeCount, type ChangeSession, type StartInput } from "./change/change.js";
import { frozenNow, look, rebase } from "./change/base.js";
import { resultPacket, giveGreenLight, type ResultChoice, type ResultObject } from "./change/result.js";
import { capsOf, type Progress } from "./change/session.js";
import type { VerifyRecord } from "./backport/change.js";
import { clockNow } from "./clock.js";
import { applyRefactor, previewRefactor, type Refactor } from "./change/refactor.js";

/**
 * The use cases of the engine, one function each. The command line calls them and prints what they
 * return; the server will call the same functions. None of them reads the terminal.
 */

export interface Session {
  root: string;
  /** Replaces the provider the configuration names: a recording, in tests and replays. */
  provider?: Provider;
  runId?: string;
  now?: () => Date;
  sleep?: (ms: number) => Promise<void>;
  /** Replaces the programs a pack's adapter runs. For tests. */
  exec?: Exec;
  /** Told every entry of the run log as it is written: model calls, gates, generations. */
  onEvent?: (entry: Obj) => void;
  /** Set by the eval suite: the models are being measured, so the accepted baseline does not bind them yet. */
  evaluating?: boolean;
  /** A cold run: the call cache is neither read nor written. */
  cold?: boolean;
  /** Aborted when a person cancels the run (the server's rpc.cancel): no model call starts after it. */
  signal?: AbortSignal;
  /** Told each part of a Change's step as it starts (0114); the server sends it as its `progress` event. */
  onProgress?: (progress: Progress) => void;
}

function stamp(date: Date): string {
  return date.toISOString().replace(/[-:]/g, "").replace(/\..*$/, "").replace("T", "-");
}

/** Builds what a gate needs to call models. Fails when the configuration is missing or names an unpinned model. */
export async function contextOf(session: Session): Promise<GateContext> {
  const now = session.now ?? (() => clockNow());
  const ws = Workspace.load(session.root);
  if (!ws.config) {
    const why = ws.diagnostics.filter((d) => d.file.endsWith("config.yaml")).map((d) => `${d.ruleId}: ${d.message}`);
    throw new Error(why.length > 0 ? `.sherpa/config.yaml is refused: ${why.join("; ")}` : "there is no .sherpa/config.yaml");
  }
  // Two mandatory rules in conflict block every run until a person fixes the rules.
  const conflicts = ws.diagnostics.filter((d) => d.ruleId === "rules/mandatory-conflict");
  if (conflicts.length > 0) throw new Error(`no run starts while mandatory rules conflict: ${conflicts.map((d) => d.message).join("; ")}`);
  let provider: Provider | ((name: string) => Promise<Provider>) | undefined = session.provider;
  if (!provider) {
    const recording = process.env["SHERPA_RECORDING"];
    if (recording) provider = ScriptedProvider.fromFile(isAbsolute(recording) ? recording : join(session.root, recording));
    else if (ws.config["provider"] === "recorded") throw new Error("the configuration names the recorded provider; set SHERPA_RECORDING to the recording to replay");
    else {
      // A model is used for real only after G0 measured it: once a baseline is accepted, the pinned models are the accepted ones.
      const accepted = session.evaluating ? undefined : acceptedModels(session.root);
      const fresh = Object.entries((ws.config["roles"] ?? {}) as Record<string, Obj>).filter(([role, r]) => accepted && accepted[role] !== r["model"]);
      if (fresh.length > 0) throw new Error(`G0: ${fresh.map(([role, r]) => `${role} names ${r["model"]} and the accepted baseline has ${accepted![role] ?? "no model for it"}`).join("; ")}. Run "sherpa eval" and accept its result before the new model is used`);
      provider = providerResolver(ws.config);
    }
  }
  const runner = new ModelRunner({ root: session.root, config: ws.config, provider, runId: session.runId ?? `run-${stamp(now())}`, now, ...(session.sleep ? { sleep: session.sleep } : {}), ...(session.onEvent ? { onEvent: session.onEvent } : {}), ...(session.cold ? { cold: true } : {}), ...(session.signal ? { signal: session.signal } : {}) });
  return { root: session.root, runner, now, ...(session.exec ? { exec: session.exec } : {}) };
}

export function irCheck(root: string): { files: string[]; diagnostics: Diagnostic[]; ok: boolean } {
  const ws = Workspace.load(root);
  const diagnostics = checkWorkspace(ws);
  return { files: ws.files.map((f) => f.path), diagnostics, ok: !hasErrors(diagnostics) };
}

export function irLink(root: string): { changed: string[] } {
  return { changed: writeLinks(root) };
}

export function irView(root: string): { written: string[]; problems: string[]; ok: boolean } {
  const out = writeViews(root);
  return { ...out, ok: out.problems.length === 0 };
}

export function irGraph(root: string, id?: string): { graphs: { id: string; title: string; diagram: string; mermaid: string }[]; problems: string[]; ok: boolean } {
  const ws = Workspace.load(root);
  const graphs = id ? projectFile(ws.file(id) ?? fail(`there is no IR ${id}`)) : [projectDependencies(ws), ...ws.files.flatMap(projectFile)];
  const problems = graphs.flatMap(graphProblems);
  return { graphs: graphs.map((g) => ({ id: g.id, title: g.title, diagram: g.diagram, mermaid: toMermaid(g) })), problems, ok: problems.length === 0 };
}

export function irVectors(root: string, id: string): Obj {
  const ws = Workspace.load(root);
  return buildVectors(ws, ws.file(id) ?? fail(`there is no IR ${id}`)) as unknown as Obj;
}

/** A key in an act's options only when there is one: a project that does not sign passes none (0179). */
const keyed = (key: string | undefined): { key?: string } => (key === undefined ? {} : { key });

function fail(message: string): never {
  throw new Error(message);
}

export async function irWrite(session: Session, briefId: string) {
  const ctx = await contextOf(session);
  const attempts = (Workspace.load(session.root).config!["limits"] as Obj)["writerAttempts"] as number;
  return writeIr(ctx.runner!, session.root, briefId, attempts, { now: ctx.now() });
}

/** The reviser answers the open findings of G2 on a draft: operations on its elements, a rejection with evidence, or a question. */
export async function irRevise(session: Session, id: string) {
  checkWaiting(session.root, id, session.now?.() ?? clockNow());
  const ctx = await contextOf(session);
  // Errors of G2's first layer are not findings: the reviser repairs them with operations, as it does for the writer (0059).
  let first: GateResult | undefined;
  try {
    const { runner: _model, ...programs } = ctx;
    first = await runGate(programs, "G2", id);
  } catch {
    first = undefined; // the first layer passed, and the next needs a model: nothing to repair here
  }
  // Only what the draft itself can fix: not a provider still a draft, an edit outside the engine, or a locked scenario.
  const draft = Workspace.load(session.root).file(id)?.data["status"] !== "frozen";
  const firstErrors = draft && first?.layers[0]?.status === "fail" ? first.layers[0].diagnostics.filter((d) => d.severity === "error" && !d.ruleId.startsWith("freeze/") && d.ruleId !== "ir/hand-edited" && d.ruleId !== "scenario/locked") : [];
  // A text of the IR that puts the packet out of words (R1) is the reviser's to rewrite, as the first layer's errors are (0059 §10).
  const current = Workspace.load(session.root);
  const errors = firstErrors.length > 0 || !draft || first?.layers[0]?.status === "fail" || !current.file(id) ? firstErrors : irTextLanguage(current, current.file(id)!);
  if (errors.length > 0) {
    const n = readLog(session.root, Workspace.load(session.root).file(id)?.path ?? "").length;
    const repaired = await repairDraft(ctx.runner!, session.root, id, errors, `ir.revise.repair:${id}:${n}`, ctx.now());
    const after = Workspace.load(session.root);
    const diagnostics = checkWorkspace(after).filter((d) => d.file === after.file(id)?.path && d.severity === "error");
    return { ok: repaired.refused.length === 0 && diagnostics.length === 0, ir: id, applied: repaired.applied, refused: repaired.refused, answers: [], questions: [], diagnostics, repaired: errors.map((d) => `${d.ruleId}: ${d.message}`) };
  }
  return reviseIr(ctx.runner!, session.root, id, ctx.now());
}

/** The policy's verdicts on the frozen versions of an IR, or on one version: in shadow, recorded at freeze (0057). */
export function policyShow(root: string, id: string, version?: string): Verdict[] {
  const ws = Workspace.load(root);
  const versions = version ? [version] : [...new Set([...(ws.frozen.get(id) ?? []).map((c) => c.version), ...(ws.file(id) ? [ws.file(id)!.version] : [])])];
  const found = versions.map((v) => loadVerdict(root, id, v)).filter((v): v is Verdict => v !== undefined);
  if (found.length === 0) throw new Error(`there is no verdict of the policy on ${id}${version ? ` ${version}` : ""}: it is written when a version is frozen`);
  return found;
}

/** The scenario writer proposes scenarios for a draft feature, from the intent and the vocabulary only (R4, 0055). */
export async function scenarioPropose(session: Session, id: string, intent?: string) {
  checkWaiting(session.root, id, session.now?.() ?? clockNow());
  const ctx = await contextOf(session);
  return proposeScenarios(ctx.runner!, session.root, id, { ...(intent !== undefined ? { intent } : {}), now: ctx.now() });
}

/**
 * Applies again the recorded operations of every draft (or of the one named), with no model, and compares the bytes.
 * Writes nothing. CI runs it on a clean clone.
 */
export function irReplay(root: string, id?: string): { ok: boolean; files: Replayed[] } {
  const path = id ? Workspace.load(root).file(id)?.path : undefined;
  if (id && !path) throw new Error(`there is no IR ${id}`);
  const replayed = (path ? [path] : drafts(root)).map((f) => replay(root, f));
  return { ok: replayed.every((r) => r.ok), files: replayed };
}

/**
 * The reviser's operations on a draft, applied all or none and recorded as an edit. No person reaches it since S1-18 (T9: a
 * person never edits the IR; it is neither a method nor a command): kept for tests that make drafts. A frozen file is refused.
 */
export function irEdit(root: string, id: string, patches: Patch[], now = clockNow()): { ir: string; applied: number; refused: string[]; diagnostics: Diagnostic[]; ok: boolean } {
  const ws = Workspace.load(root);
  const file = ws.file(id) ?? fail(`there is no IR ${id}`);
  if (file.data["status"] === "frozen") throw new Error(`${id} is frozen: open a new version first ("ir bump"), then edit the draft`);
  const refused: string[] = [];
  let text = file.source.text;
  const steps: { before: string; after: string; op: Extract<Operation, { kind: "set" }> }[] = [];
  for (const patch of patches) {
    if ((patch.file ?? file.path) !== file.path) {
      refused.push(`${patch.file}: this edit is of ${file.path}`);
      continue;
    }
    try {
      const op = { ...operationOf(text, { ...patch, file: file.path }), by: "edit" as const };
      const after = applyOperation(text, op)!;
      steps.push({ before: text, after, op });
      text = after;
    } catch (e) {
      refused.push(`${patch.op} ${patch.at}: ${(e as Error).message}`);
    }
  }
  refused.push(...schemaAdded(file.source.text, text, file.path));
  if (refused.length > 0) return { ir: id, applied: 0, refused, diagnostics: [], ok: false };
  for (const step of steps) recordOperation(root, file.path, step.before, step.after, step.op, { role: "person", at: now });
  if (steps.length > 0) writeText(join(root, file.path), text);
  const diagnostics = checkWorkspace(Workspace.load(root)).filter((d) => d.file === file.path && d.severity === "error");
  return { ir: id, applied: steps.length, refused: [], diagnostics, ok: diagnostics.length === 0 };
}

export function irBump(root: string, id: string, level: Level) {
  return bumpIr(root, id, level);
}

/** What the run log keeps of a gate that ran: enough to count build and test rates, findings and stops later. */
function gateRecord(result: GateResult, durationMs?: number): Obj {
  const diagnostics = result.layers.flatMap((l) => l.diagnostics);
  const findings = result.layers.flatMap((l) => l.findings);
  return {
    event: "gate",
    gate: result.gate,
    artifact: result.artifact,
    ir: result.artifact.split("@")[0],
    status: result.status,
    layers: result.layers.map((l) => ({ layer: l.layer, name: l.name, status: l.status, diagnostics: l.diagnostics.filter((d) => d.severity === "error").length, findings: l.findings.length })),
    rules: [...new Set(diagnostics.filter((d) => d.severity === "error").map((d) => d.ruleId))].sort(),
    findings: findings.map((f) => ({ id: f.id, severity: f.severity, status: f.status })),
    ...(result.approval ? { approval: result.approval } : {}),
    // The packet's hash ties a gate that waits for a person to the approval that ends the wait: the lead time (0054).
    ...(result.packet ? { packetHash: hashOf(result.packet) } : {}),
    ...(durationMs !== undefined ? { durationMs } : {}),
  };
}

const since = (started: number) => Math.round(performance.now() - started);

export async function gateRun(session: Session, gate: string, artifact: string) {
  const ctx = await contextOf(session);
  const started = performance.now();
  const result = await runGate(ctx, gate, artifact);
  ctx.runner!.record(gateRecord(result, since(started)));
  return result;
}

/** Runs a gate and gives what a person would approve: its packet and the packet's hash. */
export async function gatePacket(session: Session, gate: string, artifact: string) {
  const ctx = await contextOf(session);
  const started = performance.now();
  const out = await packetOf(ctx, gate, artifact);
  ctx.runner!.record(gateRecord(out.result, since(started)));
  // A behavior packet is read as text, computed from the object that is hashed and signed.
  return { ...out, ...(out.packet?.["kind"] === "behavior" ? { text: renderPacket(out.packet as unknown as BehaviorPacket) } : {}) };
}

/**
 * Approves the packet a person was shown, by its hash, signed with their key (`key`, else the key of their settings).
 * A policy never approves through here: its record is written by freeze alone.
 */
export async function gateApprove(session: Session, gate: string, artifact: string, packetHash: string, key?: string) {
  if (POLICY.test(key ?? "")) throw new Error("a policy does not approve: only freeze writes its record");
  if (gate !== "G5") throw new Refused("gate/flow-only", `gate/flow-only: ${gate} has no approval of its own; a flow's green light is the one approval before G5 (0183). Start a flow ("sherpa flow start")`);
  // A subject that waits for an answer, or is parked, is not approved meanwhile (0053).
  checkWaiting(session.root, artifact.split("@")[0]!, session.now?.() ?? clockNow());
  const ctx = await contextOf(session);
  const started = performance.now();
  const out = await approve(ctx, gate, artifact, packetHash, actKey(session.root, key));
  ctx.runner!.record(gateRecord(out.result, since(started)));
  if (out.approval) ctx.runner!.record({ event: "approval", gate, artifact, ir: artifact.split("@")[0], approval: out.approval.id, by: out.approval.by });
  return out;
}

export interface InterviewInput {
  request?: string;
  answers?: string[];
  ask?: (question: string) => Promise<string>;
}

/** Reads a fixture of an interview: what the developer asks for and their answers, in order. */
export function interviewFixture(path: string): InterviewInput {
  const data = parse(readFileSync(path, "utf8")) as { request?: string; answers?: string[] };
  return { ...(data.request ? { request: data.request } : {}), answers: data.answers ?? [] };
}

export async function interviewRun(session: Session, briefId: string, input: InterviewInput) {
  const ctx = await contextOf(session);
  const limits = Workspace.load(session.root).config!["limits"] as Obj;
  const out = await interview(ctx.runner!, session.root, briefId, input, { questions: (limits["interviewQuestions"] as number | undefined) ?? 20, attempts: limits["writerAttempts"] as number });
  return {
    turns: out.transcript.turns.length,
    ...(out.question ? { question: out.question } : {}),
    ...(out.brief ? { brief: out.brief.loaded.source.file, hash: out.brief.hash, diagnostics: out.brief.diagnostics } : {}),
  };
}

/** The incremental interview of a new feature (0172): as far as the transcript goes, then the brief's additions, merged by program. */
export async function interviewDeltaRun(session: Session, briefId: string, transcript: string) {
  const ctx = await contextOf(session);
  const limits = Workspace.load(session.root).config!["limits"] as Obj;
  const out = await deltaInterview(ctx.runner!, session.root, briefId, transcript, {}, { questions: (limits["interviewQuestions"] as number | undefined) ?? 20, attempts: limits["writerAttempts"] as number, ...(typeof limits["interviewReadBack"] === "number" ? { readBack: limits["interviewReadBack"] as number } : {}) });
  return {
    turns: out.transcript.turns.length,
    ...(out.question ? { question: out.question } : {}),
    ...(out.brief ? { brief: out.brief.loaded.source.file, hash: out.brief.hash, diagnostics: out.brief.diagnostics } : {}),
    ...(out.refused ? { refused: out.refused } : {}),
  };
}

/** The IR writer on a new feature: the new files beside the frozen ones, and the edits of those that change (0172). */
export async function irWriteDelta(session: Session, briefId: string, transcript: string) {
  const ctx = await contextOf(session);
  const attempts = (Workspace.load(session.root).config!["limits"] as Obj)["writerAttempts"] as number;
  return writeIrDelta(ctx.runner!, session.root, briefId, transcript, attempts, { now: ctx.now() });
}

export function findingList(root: string, gate: string, artifact: string): { findings: Finding[] } {
  return { findings: loadFindings(root, gate, artifact) };
}

export function findingAnswer(root: string, gate: string, artifact: string, id: string, action: "accept" | "reject", evidence: string | undefined, now = clockNow()) {
  return answerFinding(root, gate, artifact, id, action, evidence, now);
}

/** The decision of a person on a finding, recorded in the decision log of the IR; at G3 the artifact is `<ir>@<target>`. */
/** A person decides an escalated finding: the decision is signed with their key (`key`, else the key of their settings). */
export function findingDecide(root: string, gate: string, artifact: string, id: string, action: "uphold" | "dismiss", reason: string, key?: string, now = clockNow()) {
  const file = gate === "G1" ? undefined : Workspace.load(root).file(artifact.split("@")[0]!);
  const log = gate === "G1" ? artifact : ((file?.data["log"] as string | undefined) ?? fail(`${artifact} names no decision log to record the decision in`));
  return decideFinding(root, gate, artifact, id, action, actKey(root, key), reason, log, now);
}

/** A person adds a decision, signed. A code entry names the elements it touches, or the IR's authors never read it. */
export function decisionAdd(root: string, log: string, decision: string, options: { supersedes?: string; rejected?: string[]; side?: "spec" | "code"; touches?: string[]; change?: string; key?: string } = {}, now = clockNow()): { id: string } {
  const entry = {
    decision,
    source: "spec",
    ...(options.rejected?.length ? { rejected: options.rejected } : {}),
    ...(options.supersedes ? { supersedes: options.supersedes } : {}),
    ...(options.side ? { side: options.side } : {}),
    ...(options.touches?.length ? { touches: options.touches } : {}),
    ...(options.change ? { change: options.change } : {}),
  };
  return { id: appendDecision(root, log, signAnswer(root, entry, actKey(root, options.key), now), now) };
}

/**
 * An owner closes an open question, signed: one of a brief, or one the reviser asked about an IR (by the finding it was asked
 * on). With `convention`, the answer to a question of a brief also becomes a convention.
 */
export function questionClose(root: string, subject: string, questionId: string, how: { answer?: string; convention?: string; key?: string }, now = clockNow()): { decision: string; convention?: string } {
  if (Workspace.load(root).file(subject)) {
    if (how.convention !== undefined) throw new Error("a convention comes from the answer to a question of a brief");
    return closeIrQuestion(root, subject, questionId, { ...(how.answer !== undefined ? { answer: how.answer } : {}), ...keyed(actKey(root, how.key)) }, now);
  }
  const briefId = subject;
  return closeQuestion(root, briefId, questionId, { ...(how.answer !== undefined ? { answer: how.answer } : {}), ...(how.convention !== undefined ? { convention: how.convention } : {}), ...keyed(actKey(root, how.key)) }, now);
}

/** What waits for each person: the open and parked questions, by person, with their due dates. */
export function inboxList(root: string, now = clockNow()) {
  return { entries: inbox(root, now), questions: allQuestions(root, now).filter((q) => q.status !== "closed") };
}

/** Tells, through the command of the user's settings, what was born, fell due or was parked since last time. */
export function inboxNotify(root: string, now = clockNow()) {
  return notify(root, now);
}

/** Lets a parked question wait again, signed by the person who reopens it. */
export function inboxReopen(root: string, subject: string, questionId: string, key?: string, now = clockNow()) {
  return reopenQuestion(root, subject, questionId, actKey(root, key), now);
}

/** Stores a snapshot of a documentation page, so that a citation can be checked again without the web. */
export function sourceHash(root: string, path: string): { path: string; hash: string } {
  const full = isAbsolute(path) ? path : join(root, path);
  if (!existsSync(full)) throw new Error(`there is no file ${path}`);
  return { path, hash: sha256(readFileSync(full, "utf8")) };
}

/** Where everything stands: briefs, IR files, what waits for a person, and what the models have cost. */
export function status(root: string, loaded?: Workspace): Obj {
  const ws = loaded ?? Workspace.load(root);
  const paths = new Paths(root);
  // What a client is told is what the gates count (S0-09): a brief a person confirmed, an IR a green light names (0183).
  const lit = greenLightLookup(root);
  const briefs = listFiles(join(paths.dir, "briefs"), ".brief.yaml").map((path) => {
    const id = basename(path, ".brief.yaml");
    const brief = loadBrief(root, id)!;
    const confirmed = briefConfirmed(root, id, brief.hash);
    return {
      id,
      hash: brief.hash,
      valid: brief.diagnostics.length === 0,
      confirmed: confirmed ? { by: confirmed.by, at: confirmed.at, ...(confirmed.change ? { change: confirmed.change } : {}), ...(confirmed.greenLight ? { greenLight: confirmed.greenLight } : {}) } : null,
      openQuestions: brief.diagnostics.length === 0 ? openQuestions(root, brief).map((q) => ({ id: q["id"], closesAt: q["closesAt"], owner: q["owner"] })) : [],
    };
  });
  const irs = ws.files.map((file) => ({
    id: file.id,
    kind: file.kind,
    version: file.version,
    status: file.data["status"],
    hash: irHash(file.data),
    greenLight: lit(file.id, irHash(file.data))?.id ?? null,
    frozenVersions: (ws.frozen.get(file.id) ?? []).map((c) => c.version),
    ladder: ladderCount(file),
    openFindings: loadFindings(root, "G2", file.id).filter((f) => f.status !== "dismissed").length,
  }));
  const entries = listFiles(join(paths.dir, "runs"), ".jsonl").flatMap(readLines);
  const calls = entries.filter((e) => e["event"] === "call");
  // The code of each target: what is written, what waits, what a person changed by hand, and G3's verdict on each IR's code.
  let targets: Obj;
  try {
    targets = (metricsOf(root, undefined, ws)["targets"] ?? {}) as Obj;
  } catch (error) {
    targets = { problem: (error as Error).message };
  }
  // A composition is complete on its targets when its last G4 passed: parity, or a declared variance, and every approval.
  const g4 = Object.fromEntries(
    ws.files
      .filter((f) => f.kind === "composition")
      .map((f) => {
        const last = entries.filter((e) => e["event"] === "gate" && e["gate"] === "G4" && e["artifact"] === f.id).at(-1);
        return [f.id, last ? { status: last["status"], at: last["at"] } : null];
      }),
  );
  // How each target delivers each composition, and where that comes from (M17): the IDE reads it here, with no new method.
  const delivery = Object.fromEntries(ws.files.filter((f) => f.kind === "composition").map((f) => [f.id, Object.fromEntries(asArray<string>(f.data["app"]?.["targets"]).map((t) => [t, (({ form, source }) => ({ form, source }))(deliveryChoice(ws, f, t))]))]));
  const only = Object.keys(delivery).length === 1 ? (Object.values(delivery)[0] as Obj) : undefined;
  if (only && targets && typeof targets === "object" && !("problem" in targets)) for (const [t, d] of Object.entries(only)) targets[t] = { ...((targets[t] as Obj | undefined) ?? {}), delivery: d };
  // A frozen version whose approval has no record in approvals/ (S1-08): listed for a person to look at, never repaired here.
  const approvalsDir = paths.approvals();
  // A frozen version is approved when the record its freeze names exists, or a green light names its content: the green
  // lights of a project rewritten by 0183 list the approvals its frozen files still name (frozen files never change).
  const unapproved = [...ws.frozen.entries()].flatMap(([id, copies]) =>
    copies.flatMap((c) => {
      const approval = (c.data["frozen"] as { approval?: string } | undefined)?.approval;
      return approval && !existsSync(join(approvalsDir, `${approval}.yaml`)) && !lit(id, irHash(c.data)) ? [{ ir: id, version: c.version, approval }] : [];
    }),
  );
  return {
    problems: ws.diagnostics.filter((d) => d.severity === "error").length,
    ...(unapproved.length > 0 ? { unapproved } : {}),
    briefs,
    irs,
    targets,
    delivery,
    g4,
    models: {
      calls: calls.length,
      cached: calls.filter((c) => c["cached"]).length,
      costUsd: Number(calls.reduce((sum, c) => sum + (c["costUsd"] as number), 0).toFixed(6)),
    },
  };
}
export { registerProvider } from "./model/providers.js";

/** Generates the code of a target from the frozen IR files. */
/**
 * Generates a target cold, in a copy of the project that is thrown away: every model unit is written again from the IR alone,
 * with no cache of units or calls and no previous file. Nothing in the project changes but the run log, which counts the cost.
 * It answers one question: does the IR suffice to write this code again.
 */
export async function generateCold(session: Session, target: string, only?: string, exec?: Exec): Promise<GenerateResult & { cold: true }> {
  const copy = tempFolder(join(tmpdir(), "sherpa-cold-"));
  try {
    cpSync(session.root, copy, { recursive: true, filter: (from) => !/\/(\.git|\.sherpa\/cache|\.sherpa\/runs|\.swiftpm|\.build|build|\.gradle|DerivedData)$/.test(from) });
    const ctx = await contextOf({ ...session, cold: true });
    const result = await generate({ ...ctx, root: copy }, target, only, exec ?? session.exec, { cold: true });
    for (const o of result.irs) ctx.runner!.record({ event: "generate", cold: true, target, ir: o.ir, status: o.status, firstPass: o.status === "done" && o.attempts.reduce((n, a) => n + a.checks, 0) === 0, failedChecks: o.attempts.reduce((n, a) => n + a.checks, 0) });
    return { ...result, cold: true };
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

export async function generateRun(session: Session, target: string, only?: string, exec?: Exec) {
  const ctx = await contextOf(session);
  const result = await generate(ctx, target, only, exec ?? session.exec);
  for (const o of result.irs) {
    const failed = o.attempts.reduce((n, a) => n + a.checks, 0);
    ctx.runner!.record({
      event: "generate",
      target,
      ir: o.ir,
      status: o.status,
      units: Object.fromEntries(["current", "revalidated", "cache", "model", "repair"].map((how) => [how, o.units.filter((u) => u.how === how).length])),
      // The first check after the first writing passed: nothing had to be repaired.
      firstPass: o.status === "done" && failed === 0,
      failedChecks: failed,
      tests: o.check?.tests.length ?? 0,
      testsPassed: o.check?.tests.filter((t) => t.passed).length ?? 0,
      ...(o.gap ? { gap: o.gap } : {}),
      ...(o.defect ? { defect: o.defect } : {}),
      ...(o.triage ? { triage: o.triage } : {}),
      durationMs: o.durationMs,
    });
  }
  return result;
}

/**
 * Takes what models wrote in another generated tree into the unit cache of this project, by unit key: the same
 * inputs then give the same file with no model call. A file that is not what its lock says is left out.
 */
export function generateReuse(root: string, from: string): { taken: number; skipped: string[] } {
  const dir = isAbsolute(from) ? from : join(root, from);
  const lockPath = join(dir, "sherpa.lock.json");
  if (!existsSync(lockPath)) throw new Error(`${from} has no sherpa.lock.json: it is not a tree sherpa generated`);
  const lock = JSON.parse(readFileSync(lockPath, "utf8")) as Lock;
  const pack = Workspace.load(root).packs.get(lock.target);
  if (lock.format === LOCK_FORMAT && !pack) throw new Error(`${from} was generated for ${lock.target}, and this project has no pack for it`);
  const hashOfFile = (content: string): string => (lock.format === LOCK_FORMAT ? sha256(bodyOf(content, (pack!.manifest["header"] as string).replace(/^\W+/, "").split("{stamp}")[0]!.trim())) : sha256(content));
  const skipped: string[] = [];
  let taken = 0;
  for (const [path, entry] of Object.entries(lock.files)) {
    // Bytes a person wrote and keeps (0090) are never taken as a model's output.
    if (entry.writer !== "model" || entry.input === "stub" || entry.origin === "person") continue;
    const file = join(dir, path);
    const content = existsSync(file) ? readFileSync(file, "utf8") : undefined;
    if (content === undefined || hashOfFile(content) !== entry.content) {
      skipped.push(path);
      continue;
    }
    // The key the bytes were last validated under is the key that gives them.
    writeText(cachePath(root, entry.validatedUnder ?? entry.input), JSON.stringify({ content, model: entry.model ?? "unknown" }));
    taken++;
  }
  return { taken, skipped };
}

/** Copies a pack that comes with the engine into the project, where people own it from then on. */
export function packInstall(root: string, target: string, force = false): { path: string; files: number } {
  const from = join(ENGINE_ROOT, "packs", target);
  if (!existsSync(join(from, "pack.yaml"))) throw new Error(`the engine has no pack for ${target}; it has: ${readdirSync(join(ENGINE_ROOT, "packs")).join(", ")}`);
  const to = join(root, ".sherpa", "packs", target);
  if (existsSync(to) && !force) throw new Error(`.sherpa/packs/${target} exists; it is the project's own. Pass --force to replace it with the engine's`);
  rmSync(to, { recursive: true, force: true });
  cpSync(from, to, { recursive: true });
  const count = (dir: string): number => readdirSync(dir, { withFileTypes: true }).reduce((n, e) => n + (e.isDirectory() ? count(join(dir, e.name)) : 1), 0);
  return { path: `.sherpa/packs/${target}`, files: count(to) };
}

/** What generating a target would write, and where every unit stands. Calls no model. */
/** Rewrites the locks of the format before M6a. Refuses, and writes nothing for that target, when a file is not what its lock says. */
/** Rewrites a stored oracle of a frozen IR (vectors or walks) with the engine's oracle version: an explicit event that reopens G3. */
export function oracleWrite(root: string, id: string, kind: OracleKind): OracleRewrite {
  return rewriteOracle(Workspace.load(root), id, kind);
}

export function generatePlan(root: string, target: string) {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  return { target, root: plan.root, units: summaryOf(ws, plan, lock), waiting: plan.waiting };
}

/** How the generated trees differ from what the engine writes for the frozen inputs. Calls no model and runs no tool. */
export function driftCheck(root: string, target?: string): { ok: boolean; entries: DriftEntry[] } {
  const entries = driftOf(root, target);
  // Drift is a tree that changed while no input did. Code that waits for a generation is not drift.
  return { ok: !entries.some((e) => e.state === "edited" || e.state === "missing" || e.state === "unknown"), entries };
}

/** Puts the engine's files back where that needs no model. */
export function driftRestore(root: string, target?: string) {
  return restoreDrift(root, target);
}

const HOOK_MARK = "# sherpa: generated code is not edited by hand";

/**
 * Installs a git pre-commit hook that refuses a commit while the generated trees have drifted.
 * A hook that sherpa did not write is left alone.
 */
export function hookInstall(root: string, command?: string): { path: string } {
  let dir = resolve(root);
  while (!existsSync(join(dir, ".git"))) {
    const up = dirname(dir);
    if (up === dir) throw new Error(`${root} is not inside a git repository`);
    dir = up;
  }
  const path = join(dir, ".git", "hooks", "pre-commit");
  if (existsSync(path) && !readFileSync(path, "utf8").includes(HOOK_MARK)) throw new Error(`${path} exists and sherpa did not write it; add "sherpa drift" to it by hand`);
  const run = command ?? `"${process.execPath}" ${process.execArgv.map((a) => `"${a}"`).join(" ")} "${process.argv[1]}"`.replace(/ +/g, " ");
  const project = relative(dir, resolve(root)) || ".";
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `#!/bin/sh\n${HOOK_MARK}\n# Written by "sherpa hook install". A change to generated code goes through the IR.\ncd "$(git rev-parse --show-toplevel)" || exit 1\nif command -v sherpa >/dev/null 2>&1; then\n  exec sherpa drift --root "${project}"\nfi\nexec ${run} drift --root "${project}"\n`);
  chmodSync(path, 0o755);
  return { path };
}

/** What the pipeline cost and where it stands, from the run logs and the files. */
export function metrics(root: string, run?: string) {
  return metricsOf(root, run);
}

/**
 * G0: runs the golden cases with the project's models, rules and packs and compares the numbers with the
 * accepted baseline. With `accept`, a passing result becomes the baseline.
 */
export async function evalRun(session: Session, options: EvalOptions & { accept?: string } = {}) {
  const now = session.now ?? (() => clockNow());
  const runId = session.runId ?? `eval-${stamp(now())}`;
  // Each case runs in its own copy, with its own run log; the session's provider and tools stand in when a test gives them.
  const inner = (root: string): Session => ({ ...session, root, runId, evaluating: true });
  const engine: EvalEngine = {
    generate: (root, target) => generateRun(inner(root), target),
    inspect: async (root, artifact, layer) => inspectG2(await contextOf(inner(root)), artifact, layer),
    revise: async (root, artifact, seed) => {
      // A new version of the frozen file is the draft the reviser works on; the seeded defect is recorded as an operation.
      const path = Workspace.load(root).file(artifact)?.path ?? fail(`there is no IR ${artifact}`);
      bumpIr(root, artifact, "minor"); // a seeded defect changes behavior: a patch version would fail version/patch once it is fixed
      const before = readFileSync(join(root, path), "utf8");
      let text = before;
      for (const e of seed.edits) {
        if (text.split(e["find"] as string).length !== 2) throw new Error(`the seed edits ${path} at a text that does not occur once: ${String(e["find"]).slice(0, 80)}`);
        text = text.replace(e["find"] as string, e["replace"] as string);
      }
      writeText(join(root, path), text);
      recordOperation(root, path, before, text, { kind: "write", text }, { role: "seed" });
      const flags = seed.findings.map((f) => ({ id: f["id"] as string, check: f["check"] as string, layer: "verifier" as const, element: f["element"] as string, message: f["message"] as string, evidence: { kind: "quote" as const, quote: f["quote"] as string }, blocks: true, verified: true }));
      mergeFindings(root, "G2", artifact, "sha256:seeded", settle(flags), ["verifier"], 2, now());
      const result = await reviseIr((await contextOf(inner(root))).runner!, root, artifact, now());
      return { answers: result.answers, refused: result.refused, diagnostics: result.diagnostics, text: readFileSync(join(root, path), "utf8"), replayed: replay(root, path).ok };
    },
    interview: (root, input) => evalInterview(inner(root), input),
    delta: (root, input) => evalDelta(inner(root), input),
    scenarios: async (root, artifact, seed) => {
      // A new version of the frozen feature, its scenarios taken away and the defect seeded, recorded as one operation.
      const path = Workspace.load(root).file(artifact)?.path ?? fail(`there is no IR ${artifact}`);
      bumpIr(root, artifact, "minor"); // a seeded defect changes behavior: a patch version would fail version/patch once it is fixed
      const before = readFileSync(join(root, path), "utf8");
      const bare = applyOperation(before, { kind: "set", by: "scenario", set: [{ path: ["scenarios"], value: [] }] })!;
      let text = bare;
      for (const e of seed.edits) {
        if (text.split(e["find"] as string).length !== 2) throw new Error(`the seed edits ${path} at a text that does not occur once: ${String(e["find"]).slice(0, 80)}`);
        text = text.replace(e["find"] as string, e["replace"] as string);
      }
      writeText(join(root, path), text);
      recordOperation(root, path, before, text, { kind: "write", text }, { role: "seed" });
      const result = await proposeScenarios((await contextOf(inner(root))).runner!, root, artifact, { now: now() });
      const ws = Workspace.load(root);
      const seeded = ws.file(artifact) ?? fail(`${artifact} does not load after the scenario writer: ${ws.diagnostics.map((d) => d.message).join("; ")}`);
      const proposed = asArray<Obj>(seeded.data["scenarios"]);
      const correct = { ...seeded, data: { ...(parse(bare) as Obj), scenarios: proposed } };
      const onCorrect = runScenarios(ws, correct);
      return {
        proposed: result.added,
        refused: result.refused,
        repaired: result.repaired,
        onSeeded: runScenarios(ws, seeded).map((r) => ({ id: r.id, ok: r.ok })),
        onCorrect: onCorrect.map((r) => ({ id: r.id, ok: r.ok, covers: asArray<string>(proposed.find((s) => s["id"] === r.id)?.["covers"]) })),
        elements: [...asArray<Obj>(seeded.data["useCases"]), ...asArray<Obj>(seeded.data["errors"])].map((e) => String(e["id"])),
      };
    },
    costOf: (root) => {
      const total = metricsOf(root)["total"] as { costUsd: number; calls: number };
      return { costUsd: total.costUsd, calls: total.calls };
    },
    ...(session.onEvent ? { note: (entry: Obj) => session.onEvent!({ at: now().toISOString(), run: runId, ...entry }) } : {}),
  };
  const result = await runEval(session.root, engine, options);
  const report = join(new Paths(session.root).dir, "reports", "eval.yaml");
  writeYaml(report, JSON.parse(JSON.stringify({ at: now().toISOString(), ...result })), "What the eval suite of G0 last measured. Written by the engine.");
  // `accept` is the key that signs: the one given, else the key of the person's settings.
  const accepted = options.accept !== undefined ? acceptEval(session.root, result, actKey(session.root, options.accept || undefined), now()) : undefined;
  return { ...result, report: relative(session.root, report), ...(accepted ? { accepted } : {}) };
}

/** Who may approve, and whether the chain of the approvers file holds and is trusted here. Calls no model. */
export function approversList(root: string): { ok: boolean; people: Person[]; root: string | null; versions: number; problems: string[] } {
  const a = loadApprovers(root);
  // A chain that is not trusted still shows who it lists, so the person can decide whether to trust it.
  const files = listFiles(approversDir(root), ".yaml");
  const listed = a.problems.length === 0 ? a.people : files.length > 0 ? (((parse(readFileSync(files.at(-1)!, "utf8")) ?? {}) as { people?: Person[] }).people ?? []) : [];
  return { ok: a.problems.length === 0, people: listed, root: a.root ?? null, versions: a.versions, problems: a.problems };
}

/**
 * Signs the next version of the approvers file from a proposal (a YAML list of people: id, name, key), with the key of
 * a person of the current version, or, for the first version, of a person it lists.
 */
export function approversSign(root: string, proposal: string, key?: string): { path: string; version: number; root?: string } {
  const people = parse(readFileSync(isAbsolute(proposal) ? proposal : join(root, proposal), "utf8")) as Person[] | { people: Person[] };
  const result = signApprovers(root, Array.isArray(people) ? people : people.people, signingKey(key));
  return { ...result, path: relative(root, result.path) };
}

/** Makes a copy sign its acts (0179): `signing: ssh` in its config, added as a line so that the file keeps its comments. */
export function signingOn(root: string): void {
  const path = join(root, ".sherpa", "config.yaml");
  const text = readFileSync(path, "utf8");
  if (/^signing:/m.test(text)) {
    if (!/^signing:\s*ssh\s*$/m.test(text)) throw new Error("this project says how it signs (signing: in .sherpa/config.yaml); a simulated signer does not change it");
    return;
  }
  writeText(path, `${text.endsWith("\n") ? text : `${text}\n`}# The acts of people are signed with SSH keys (0179): set for a simulated signer.\nsigning: ssh\n`);
}

/**
 * A simulated signer, for work on copies that sign (`signing: ssh`, set here when the copy says nothing; 0179): a throwaway key in
 * the settings directory, one person "simulated-owner", the approvers file signed and trusted with it, and
 * what came before M6a ratified. Refused where an approvers file already exists, so it never covers a real chain; every
 * record it signs says `by: simulated-owner`.
 */
export function approversSimulate(root: string, now = clockNow()): { key: string; person: string; ratified: number } {
  if (existsSync(join(approversDir(root), "0001.yaml"))) throw new Error("this project already has an approvers file; a simulated signer is only for a project without one");
  const dir = join(settingsDir(), "simulated", sha256(root).slice(7, 23));
  mkdirSync(dir, { recursive: true });
  const key = join(dir, "key");
  if (!existsSync(key)) {
    const made = spawnSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", "sherpa-simulated-owner", "-f", key]);
    if (made.status !== 0) throw new Error(`ssh-keygen could not make the simulated key: ${made.stderr}`);
  }
  const people = join(dir, "people.json");
  writeText(people, JSON.stringify([{ id: "simulated-owner", name: "Simulated owner (not a person)", key: readFileSync(`${key}.pub`, "utf8").trim() }]));
  signingOn(root);
  approversSign(root, people, key);
  approversTrust(root);
  const ratified = approvalsRatify(root, key, now).records;
  return { key, person: "simulated-owner", ratified };
}

/** Trusts, in this person's settings and never in the repository, the first version of this project's approvers file. */
export function approversTrust(root: string): { root: string; settings: string } {
  const first = join(approversDir(root), "0001.yaml");
  if (!existsSync(first)) throw new Error("there is no approvers file to trust: .sherpa/approvers/0001.yaml");
  const hash = sha256(readFileSync(first, "utf8"));
  const settings = loadSettings();
  const own = (settings.trustedRoots ?? []).filter((r) => !(process.env["SHERPA_TRUSTED_ROOTS"] ?? "").includes(r));
  return { root: hash, settings: saveSettings({ trustedRoots: [...new Set([...own, hash])] }) };
}

/** Accepts once, signed by a person, the approvals and the G0 baseline made before M6a, by the hash of their text. */
export function approvalsRatify(root: string, key?: string, now = clockNow()): { records: number; baseline: boolean } {
  const baseline = loadBaseline(root);
  const text = baseline && baseline["signature"] === undefined ? readFileSync(join(root, ".sherpa", "evals", "baseline.yaml"), "utf8") : undefined;
  const r = ratify(root, signingKey(key), now, text);
  return { records: r.records.length, baseline: r.baseline !== undefined };
}

/** Whether anything G0 watches changed since the baseline was accepted. Calls no model. */
export function evalCheck(root: string): { ok: boolean; changed: string[]; baseline: Obj | null; cases: string[] } {
  const baseline = loadBaseline(root);
  const changed = changedSince(root, baseline);
  return { ok: changed.length === 0, changed, baseline: baseline ? { acceptedBy: baseline["acceptedBy"], acceptedAt: baseline["acceptedAt"], summary: baseline["summary"], models: baseline["models"] } : null, cases: loadCases(root).map((c) => c["id"] as string) };
}

/**
 * Code people write (M12, decision 0090). Adopts a person's bytes in a generated file as a seed (rung 3: stays while it passes the
 * IR's checks, gives way to the IR when it does not; a cold generation of its IR outside the tree must pass) or as a unit (rung 4:
 * kept with a reason and an owner, renewed by a program, escalated when it fails). Signed with the key of any person of the
 * project (P-C, 0178). Refused for a template, data or test unit, for the reason `ir-gap`, and for bytes that fail the checks.
 */
export async function handAdopt(session: Session, target: string, path: string, options: { rung: "seed" | "unit"; reason?: string; owner?: string; key?: string }) {
  const ctx = await contextOf(session);
  const record = await adoptHand(ctx, target, path, {
    rung: options.rung,
    ...(options.reason !== undefined ? { reason: options.reason } : {}),
    ...(options.owner !== undefined ? { owner: options.owner } : {}),
    ...keyed(actKey(session.root, options.key)),
    cold: async (ir) => (await generateCold(session, target, ir)).ok,
  });
  ctx.runner!.record({ event: "hand", action: "adopt", target, path: record.path, ir: record.ir, rung: record.rung, ...(record.reason ? { reason: record.reason } : {}), owner: record.owner });
  return record;
}

/** Declares an edit by hand as work in progress (`in-change`): it passes the hook, and G3 and G4 refuse it until it is adopted or taken back. */
export function handDeclare(root: string, target: string, path: string, note?: string, now = clockNow()) {
  return declareHand(root, target, path, now, note);
}

/** The owner's decision on an escalated file: keep (refused when the code fails the new contract), accept (the proposal), adapt (what the person put in the tree). */
export async function handDecide(session: Session, target: string, path: string, choice: "keep" | "accept" | "adapt", key?: string) {
  const ctx = await contextOf(session);
  const out = await decideHand(ctx, target, path, choice, actKey(session.root, key));
  ctx.runner!.record({ event: "hand", action: "decide", target, path, choice });
  return out;
}

/** An owner accepts, signed, that an IR keeps more units of code people write than `limits.personUnits` on a target. */
export function handCap(root: string, target: string, ir: string, key?: string, now = clockNow()) {
  return capHand(root, target, ir, actKey(root, key), now);
}

/** Every record of code people write, and the counts by rung, reason and escalation per target. */
export function handStatus(root: string) {
  return { records: listHand(root), counts: handCounts(root) };
}

/**
 * The ladder of 5.1 for one edited file: token, platform-only, backport, seed, unit, tried in that order and recorded in
 * `.sherpa/units/ladder.jsonl`. The probes of token and backport come from the Change (M13) and the loop of M8 and are given by
 * the caller; platform-only is the person's declaration. The engine tries the seed and the unit itself.
 */
export async function handClimb(
  session: Session,
  target: string,
  path: string,
  given: { token?: () => Promise<RungAnswer>; platformOnly?: boolean; backport?: () => Promise<RungAnswer> },
  adoption: { key?: string; reason?: string; owner?: string },
): Promise<Ladder> {
  let reason = adoption.reason;
  const tryRung = async (rung: "seed" | "unit"): Promise<RungAnswer> => {
    try {
      await handAdopt(session, target, path, { rung, ...(rung === "unit" && reason !== undefined ? { reason } : {}), ...(adoption.owner !== undefined ? { owner: adoption.owner } : {}), ...(adoption.key !== undefined ? { key: adoption.key } : {}) });
      return { outcome: "taken" };
    } catch (error) {
      return { outcome: "refused", why: (error as Error).message };
    }
  };
  const probes: Partial<Record<LadderRung, () => Promise<RungAnswer>>> = {
    ...(given.token ? { token: given.token } : {}),
    "platform-only": async () => {
      if (!given.platformOnly) return { outcome: "refused", why: "not declared platform-only" };
      reason = "neutral";
      return { outcome: "taken" };
    },
    ...(given.backport ? { backport: given.backport } : {}),
    seed: () => tryRung("seed"),
    unit: () => tryRung("unit"),
  };
  const ladder = await climb(probes, { target, path, at: (session.now ?? (() => clockNow()))() });
  recordLadder(session.root, ladder);
  return ladder;
}

/** Tells the owner of each record of code people write, through the command of the user's settings, every event not told yet. */
export function handNotifyRun(root: string) {
  return handNotify(root);
}

/** The accessibility tree the view tests of a feature must read after every step of its scenarios (M14, 0100). Calls no model. */
export function viewVectorsOf(root: string, id: string): ViewVectors {
  const ws = Workspace.load(root);
  return viewVectors(ws, ws.file(id) ?? fail(`there is no IR ${id}`));
}

/**
 * G0's interview case (0081): an interview from a request, answered by the case's scripted developer, with a read-back after the
 * answers the case says, then the brief. Gives the transcript and the brief as written, whatever its checks say.
 */
export async function evalInterview(session: Session, input: { id: string; request: string; ask: (question: string, turn: Obj) => Promise<string>; readBack: number; questions: number }): Promise<{ turns: Obj[]; brief?: Obj }> {
  const ctx = await contextOf(session);
  const limits = (Workspace.load(session.root).config?.["limits"] ?? {}) as Obj;
  const out = await interview(ctx.runner!, session.root, input.id, { request: input.request, ask: input.ask }, { questions: input.questions, attempts: (limits["writerAttempts"] as number | undefined) ?? 3, readBack: input.readBack });
  return { turns: loadTranscript(session.root, input.id)?.turns ?? out.transcript.turns, ...(out.brief ? { brief: out.brief.data } : {}) };
}

/**
 * G0's incremental interview case (0172): on the copy's brief, the new request answered by the case's scripted developer, the
 * brief's additions merged; with `propose`, the IR writer beside the frozen files, with no G1 in the copy thrown away (no key read). Gives what a program labels.
 */
export async function evalDelta(session: Session, input: { brief: string; request: string; ask: (question: string, turn: Obj) => string; propose: boolean }) {
  const ctx = await contextOf(session);
  const root = session.root;
  // Every frozen version, by its content: a frozen file written over, or gone, changes this.
  const frozenOf = (): Record<string, string> => frozenNow(root);
  const frozenBefore = frozenOf();
  const before = loadBrief(root, input.brief)?.data ?? fail(`there is no brief ${input.brief}`);
  const id = startDelta(root, input.brief, input.request);
  const limits = (Workspace.load(root).config?.["limits"] ?? {}) as Obj;
  const out = await deltaInterview(ctx.runner!, root, input.brief, id, { ask: async (q, t) => input.ask(q, t) }, { questions: (limits["interviewQuestions"] as number | undefined) ?? 20, attempts: (limits["writerAttempts"] as number | undefined) ?? 3 });
  let written: { ok: boolean; files: string[]; edited: string[] } | undefined;
  if (input.propose && out.brief) {
    const w = await writeIrDelta(ctx.runner!, root, input.brief, id, (limits["writerAttempts"] as number | undefined) ?? 3, { now: ctx.now(), evaluating: true });
    written = { ok: w.ok, files: w.files, edited: w.edited };
  }
  return { turns: loadTranscript(root, id)?.turns ?? [], before, ...(out.brief ? { after: out.brief.data } : {}), ...(out.refused ? { refused: out.refused } : {}), ...(written ? { written } : {}), frozenBefore, frozenAfter: frozenOf() };
}

/**
 * Fetches ahead the Gradle a pack pins, into the user's cache, checked against the hash the installed pack holds (0082, amended
 * by M16: the pin is the pack's `tools.gradle`). Kept for one engine version beside `tools ensure`, which replaces it.
 */
// M9: determinism and measured judges (stream B). Added functions only.

/**
 * D1 (0071): what `generate` would write and call on every target, computed with no model and no tool; drift; the replay of
 * every draft. CI runs it on a clean clone: 0 calls, 0 writes, no drift.
 */
export function replayRun(root: string): ReplayCheck {
  return replayCheck(root);
}

/** The roles a real run may not call now, each with the groups of G0's fingerprint that changed since the baseline (0070). */
export function evalBlocked(root: string): Record<string, string[]> {
  return blockedRoles(root);
}

/** The policy's verdicts at G3 on the code of an IR, on one target or all: in shadow, written beside each approval (0075). */
export function policyShowG3(root: string, id: string, target?: string): G3Verdict[] {
  return loadG3Verdicts(root, id, target);
}

/**
 * The canary of G0 (0072): the judges' cases run again with the models as they are, compared case by case with the accepted
 * baseline. It accepts nothing; a role whose case fell is drifted in P7 until a new baseline is accepted.
 */
export async function evalCanary(session: Session, options: EvalOptions = {}): Promise<{ canary: Canary; path: string; result: Obj }> {
  const now = session.now ?? (() => clockNow());
  // `--case` narrows the canary to the cases named among those it would run.
  const canary = canaryCases(session.root, options.projectOnly === true);
  const cases = options.cases ? canary.filter((id) => options.cases!.includes(id)) : canary;
  const result = (await evalRun(session, { ...options, cases })) as Obj;
  const written = writeCanary(session.root, result, now());
  return { canary: written.canary, path: relative(session.root, written.path), result };
}

/** One run of the cold proof: each chosen unit, how it came to be, and whether its IR passed its check at the first try. */
export interface ColdRun {
  run: number;
  units: { unit: string; how: string; ir: string; status: string; firstPass: boolean }[];
}

/**
 * The cold proof's harness (0073, D2): the chosen units are written `k` times from nothing (no cache, no previous file),
 * each time on a fresh copy of the project, with every other unit as it is. The proof holds when every run passes its
 * check with no repair of a chosen unit. Nothing of the project changes but its run log and the report
 * `.sherpa/reports/cold-proof-<target>.yaml`. The choice is `coldUnits`' unless the caller names units.
 */
export async function coldProof(session: Session, target: string, options: { k?: number; n?: number; units?: string[] } = {}): Promise<{ target: string; k: number; chosen: ColdChoice[]; runs: ColdRun[]; holds: boolean; report: string }> {
  const k = options.k ?? 3;
  const all = coldUnits(session.root, target, Number.MAX_SAFE_INTEGER);
  const chosen = options.units ? options.units.map((id) => all.find((c) => c.unit === id) ?? (() => { throw new Error(`${id} is not a unit the cold proof can write from nothing on ${target}`); })()) : all.slice(0, options.n ?? 3);
  if (chosen.length === 0) throw new Error(`nothing on ${target} for the cold proof: no machine, state holder, use case with a call or view a model writes`);
  // No answer of the runner's cache either: the chosen units are written by a model each time.
  const ctx = await contextOf({ ...session, cold: true });
  const coldUnitIds = new Set(chosen.map((c) => c.unit));
  const runs: ColdRun[] = [];
  for (let run = 1; run <= k; run++) {
    const copy = tempFolder(join(tmpdir(), "sherpa-cold-proof-"));
    try {
      cpSync(session.root, copy, { recursive: true, filter: (from) => !/\/(\.git|\.sherpa\/cache|\.sherpa\/runs|\.swiftpm|\.build|build|\.gradle|DerivedData)$/.test(from) });
      const result = await generate({ ...ctx, root: copy }, target, undefined, session.exec, { coldUnits: coldUnitIds });
      const units = chosen.map((c) => {
        const outcome = result.irs.find((o) => o.units.some((u) => u.unit === c.unit));
        const how = outcome?.units.filter((u) => u.unit === c.unit).at(-1)?.how ?? "not written";
        return { unit: c.unit, how, ir: outcome?.ir ?? "", status: outcome?.status ?? "skipped", firstPass: outcome !== undefined && outcome.status === "done" && outcome.attempts.reduce((n, a) => n + a.checks, 0) === 0 };
      });
      runs.push({ run, units });
      ctx.runner!.record({ event: "cold-proof", target, run, units });
    } finally {
      rmSync(copy, { recursive: true, force: true });
    }
  }
  const holds = runs.every((r) => r.units.every((u) => u.status === "done" && u.how === "model"));
  const paths = new Paths(session.root);
  const report = join(paths.dir, "reports", `cold-proof-${target}.yaml`);
  writeYaml(report, { target, k, at: (session.now ?? (() => clockNow()))().toISOString(), chosen, runs, holds }, "The cold proof (0073): chosen units written from nothing k times. Written by the engine.");
  return { target, k, chosen, runs, holds, report: relative(session.root, report) };
}

/** The units the cold proof would choose on a target, and why (0073). */
export function coldProofUnits(root: string, target: string, n = 3): ColdChoice[] {
  return coldUnits(root, target, n);
}

/*
 * The backport of a change from code into the IR (M8, plan 2.4, 4.3): one function per step a person or a script takes.
 * Every model call of a change runs under the change's ID as its run, so that its cost is the run log of that ID (0060–0064).
 */

/** Stops a change at its caps (6.2): past the soft cap a person is asked, past the hard one nothing more is spent. */
function changeBudget(root: string, id: string): void {
  // One check for every step, with the high-risk pair for a high-risk IR (S1-16, Appendix A #7).
  changeCaps(root, id);
}

/** Opens a change from a diff of the code of one target (a unified diff, its text or its file). */
export function changeOpen(root: string, input: { target: string; diff?: string; diffFile?: string; given?: string; blind?: boolean; ir?: string; id?: string }, now = clockNow()): ChangeRecord {
  const diff = input.diff ?? (input.diffFile ? readFileSync(isAbsolute(input.diffFile) ? input.diffFile : join(root, input.diffFile), "utf8") : fail("a change is opened with a diff"));
  return openChange(root, { target: input.target, diff, ...(input.given !== undefined ? { given: input.given } : {}), ...(input.blind ? { blind: true } : {}), ...(input.ir ? { ir: input.ir } : {}), ...(input.id ? { id: input.id } : {}) }, now);
}

/** The diff reader asks its questions about a change (2.4 step 1). */
export async function changeRead(session: Session, id: string) {
  changeBudget(session.root, id);
  const ctx = await contextOf({ ...session, runId: id });
  return readChange(ctx.runner!, session.root, id, ctx.now());
}

export function changeAnswer(root: string, id: string, questionId: string, answer: string, now = clockNow()) {
  return answerQuestion(root, id, questionId, answer, now);
}

/** The person's intent, in their own words; refused when it copies the reader (2.4 step 2). */
export function changeIntent(root: string, id: string, text: string, options: { neutral?: boolean; key?: string } = {}, now = clockNow()): ChangeRecord {
  return setIntent(root, id, text, { ...(options.neutral ? { neutral: true } : {}), ...keyed(actKey(root, options.key)) }, now);
}

/** The scenario writer proposes from the intent; C1 keeps what discriminates (2.4 step 3, 4.3). */
export async function changeScenarios(session: Session, id: string) {
  changeBudget(session.root, id);
  const ctx = await contextOf({ ...session, runId: id });
  return proposeForChange(ctx.runner!, session.root, id, ctx.now());
}

/** The Behavior packet of a change's round, in words, and its hash. */
export function changeBehaviorPacket(root: string, id: string) {
  return behaviorOf(root, id);
}

/** A person signs the Behavior packet they were shown; the new scenarios are locked (2.4 step 4). */
export function changeBehavior(root: string, id: string, packetHash: string, key?: string, now = clockNow()) {
  return signBehavior(root, id, packetHash, actKey(root, key), now);
}

/** The reviser writes the draft that passes the signed scenarios (2.4 step 5). Counted: four in a change. */
export async function changeRevise(session: Session, id: string) {
  changeBudget(session.root, id);
  // No draft, nothing to revise (a neutral intent, or no scenario kept): refused before a revision is counted.
  const ir = loadChange(session.root, id).ir;
  if (Workspace.load(session.root).file(ir)?.data["status"] === "frozen") throw new Error(`${id} has no draft of ${ir} to revise: ${ir} is frozen`);
  refuseRevisionPastLimit(session.root, id);
  const revised = await irRevise({ ...session, runId: id }, ir);
  countRevision(session.root, id);
  return revised;
}

/** C1, C2, C3 and the differential on the code, and the divergences as questions (2.4 steps 5–6, 4.3). */
/** Before a neutral edit is kept on one platform, how the specification would say it on every platform (S2-07). */
export async function changeCrossPlatform(session: Session, id: string) {
  changeBudget(session.root, id);
  const ctx = await contextOf({ ...session, runId: id });
  return proposeCrossPlatform(ctx.runner!, session.root, id, ctx.now());
}

export async function changeCheck(session: Session, id: string, exec?: Exec): Promise<ChangeRecord> {
  const change = await checkChange(session.root, id, exec ?? session.exec, session.now ?? (() => clockNow()));
  const run = change.rounds.at(-1)?.check;
  appendLine(new Paths(session.root).run(id), { at: (session.now ?? (() => clockNow()))().toISOString(), run: id, event: "change-check", change: id, status: change.status, durationMs: run?.machineMs ?? 0 });
  return change;
}

/** A person answers a divergence question: code, intent or platform (2.4 step 6). */
export function changeResolve(root: string, id: string, questionId: string, answer: "code" | "intent" | "platform", now = clockNow()) {
  return resolveGroup(root, id, questionId, answer, now);
}

/** An owner decides a change's exception packet, signed: freeze, close or park (2.4 step 7). */
export function changeDecide(root: string, id: string, choice: "freeze" | "close" | "park", key?: string, now = clockNow()) {
  return decideException(root, id, choice, actKey(root, key), now);
}

/** One change's record, or every change's. */
export function changeShow(root: string, id?: string): ChangeRecord[] {
  return id ? [loadChange(root, id)] : listChanges(root);
}

/** The table of E1 per change, with the sequential rule and the return criterion (4.2), written to `.sherpa/reports/e1.*`. */
/** The scenario writer turns an expectation held aside into a scenario, in a new context: its text and the vocabulary only (4.2). */
export async function expectTranscribe(session: Session, ir: string, text: string) {
  const ctx = await contextOf(session);
  return transcribe(ctx.runner!, session.root, ir, text);
}

/** Runs transcribed expectations on the frozen IR in the interpreter: condition 1 of E1, and the count of bugs adopted (4.2). */
export function expectCheck(root: string, ir: string, scenarios: Obj[]) {
  return checkExpectations(root, ir, scenarios);
}

// ---- M15: what an IDE reads, and the rename of an element ----

/**
 * Everything an IDE's tree views show, in one answer: the briefs, the IRs with the versions of their files, the last run of each
 * gate, every finding, every approval, every change, what waits for a person and the code people write. `version` changes when
 * any file the server watches changes.
 */
export function workspaceState(root: string, now = clockNow()) {
  const ws = Workspace.load(root);
  const base = status(root, ws) as { briefs: Obj[]; irs: Obj[] } & Obj;
  const irs = base.irs.map((ir) => {
    const file = ws.file(String(ir["id"]))!;
    return { ...ir, path: file.path, fileVersion: versionOfFile(root, file.path), view: relative(root, new Paths(root).view(basename(file.path))) };
  });
  const briefs = base.briefs.map((b) => ({ ...b, path: relative(root, new Paths(root).brief(String(b["id"]))), fileVersion: versionOfFile(root, relative(root, new Paths(root).brief(String(b["id"])))) }));
  const findings = allFindings(root).map((f) => {
    try {
      return { ...f, findings: loadFindings(root, f.gate, f.artifact) };
    } catch (error) {
      return { ...f, problem: (error as Error).message };
    }
  });
  // `counts`: the record holds as a person's approval, by the predicate the gates use (S0-09); `signed` alone does not say it.
  const holds = approvalHolds(root);
  const approvals = loadApprovals(root).map((a) => ({ id: a.id, gate: a.gate, artifact: a.artifact, artifactHash: a.artifactHash, packetHash: a.packetHash, by: a.by, at: a.at, signed: a.signature !== undefined, counts: holds(a) }));
  const changes = listChanges(root).map((c) => ({ id: c.id, target: c.target, ir: c.ir, status: c.status, ...(c.outcome ? { outcome: c.outcome } : {}), rounds: c.rounds.length, openQuestions: c.questions.filter((q) => !q.answer).map((q) => q.id), fileVersion: versionOfFile(root, relative(root, join(changesDir(root), `${c.id}.yaml`))) }));
  const stamps = [...stampsOf(root)].sort(([a], [b]) => compareText(a, b));
  return {
    root,
    version: hashOf(stamps),
    problems: base["problems"],
    briefs,
    irs,
    gates: lastGates(root),
    findings,
    approvals,
    changes,
    inbox: inbox(root, now, ws),
    hand: listHand(root),
    targets: base["targets"],
    g4: base["g4"],
    models: base["models"],
  };
}

/** One IR file as an editor opens it: its YAML, or its Markdown view, with the version of the file. */
export function irRead(root: string, id: string, view: "yaml" | "markdown" = "yaml") {
  const ws = Workspace.load(root);
  const file = ws.file(id) ?? fail(`there is no IR ${id}`);
  const viewPath = relative(root, new Paths(root).view(basename(file.path)));
  const shown = view === "markdown" ? readProjectFile(root, viewPath) : readProjectFile(root, file.path);
  return {
    id: file.id,
    kind: file.kind,
    version: file.version,
    status: file.data["status"],
    path: file.path,
    fileVersion: versionOfFile(root, file.path),
    view: viewPath,
    shown: view,
    text: shown.text,
    frozenVersions: (ws.frozen.get(file.id) ?? []).map((c) => c.version),
  };
}

/** A file of the project, for an IDE that shows it: under the root, not in .git or the cache, at most 4 MiB. */
export function fileRead(root: string, path: string) {
  return readProjectFile(root, path);
}

/** Where an element of an IR is named: its declaration, its references, the files that require it, the prose. */
export function irRefs(root: string, id: string, element: string) {
  return refsOf(root, id, element);
}

/** Renames a top-level element of a draft and its references, by recorded operations; the views are written again. */
/** The flow's IR step of a refactor (S1-18): made with no model call, in a copy, and brought in by one journaled swap. */
export function changeRefactor(session: ChangeSession, id: string) {
  return applyRefactor(session.root, id, session.now?.() ?? clockNow());
}

/** What a refactor would do, made in a copy (S1-18): the versions it opens, every value it changes, the derived names to tick. */
export function flowPreview(root: string, ir: string, refactor: Refactor, now = clockNow()) {
  return previewRefactor(root, ir, refactor, now);
}

/** A rename made by the engine, for its own steps and for tests (S1-18: no person reaches it; a person proposes a refactor). */
export function irRename(root: string, id: string, element: string, to: string, now = clockNow()) {
  const result = renameElement(root, id, element, to, now);
  writeViews(root);
  return result;
}

// M16: the app's delivery and release identity (stream H). Added functions only; the command line and the RPC methods are the
// integrator's (docs/parallel.md).

/** Every setting a pack declares, by target: value or reference, scope, where it came from (0141). */
export function targetShow(root: string, target?: string, options: { app?: string; env?: "debug" | "release"; group?: string } = {}) {
  return targets.targetShow(root, target, options);
}

/** Sets settings: identity fields as a new owner-signed version of the release record, the others where their scope says (0141, 0142). */
export function targetLink(root: string, target: string, sets: string[], options: { app?: string; key?: string; perProject?: boolean } = {}) {
  return targets.targetLink(root, target, sets, options);
}

export function targetUnlink(root: string, target: string, fields: string[], options: { app?: string; key?: string; perProject?: boolean } = {}) {
  return targets.targetUnlink(root, target, fields, options);
}

/** Where a secret is: a reference only. Over RPC only `ref`; `prompt` is for the command line. */
export function targetSecret(root: string, target: string, field: string, how: { ref?: string; prompt?: boolean }) {
  return targets.targetSecret(root, target, field, how);
}

/** What G5's record, floors and local layers would say; changes nothing. */
export function targetCheck(root: string, target?: string, options: { app?: string; env?: "debug" | "release"; online?: boolean } = {}) {
  return targets.targetCheck(root, target, options);
}

/** A new version of the release record with the next build number (0142). */
export function releaseCut(root: string, app: string, version: string, key?: string) {
  return targets.releaseCut(root, app, version, key);
}

export function releaseShow(root: string, app?: string) {
  return targets.releaseShow(root, app);
}

/** Fetches the tools the packs pin (0141, amends 0082); replaces toolsGradle. */
export function toolsEnsure(root: string, target?: string, tool?: string) {
  return targets.toolsEnsure(root, target, tool);
}

/** The neutral facts of an app on a target, as the project templates and G4 read them (0143). */
export function appFactsOf(root: string, app: string, target: string) {
  const ws = Workspace.load(root);
  const file = ws.file(app);
  if (!file || file.kind !== "composition") throw new Error(`there is no composition ${app}`);
  return appFacts(ws, file, target);
}

/*
 * M13, the Change (0110-0114): a Change in Code or Spec mode, its base, branch and worktree, Verify, the Result decision that
 * freezes, writes the code again and approves G3 with one signature, `ready`, and the three numbers of a Change. Every step
 * takes an optional signal that cancels it between its parts, and tells its progress through `onEvent` and `onProgress`.
 */

/** Opens a gate's context for a step of a Change: the session's, with the Change's ID as its run. */
const changeContext = (session: ChangeSession) => contextOf(session as Session);

/**
 * Starts a Change. Code mode: from the diff of an edit on one target; the token rung is tried first, by program, and anything
 * else goes through the loop of 2.4. Spec mode: on a frozen feature, with no diff. `branch` makes `change/<CH-n>`;
 * `worktree` makes a git worktree on that branch and opens the Change there (its `worktree` is the root of every later step).
 */
export function changeStart(root: string, input: StartInput & { diffFile?: string }, now = clockNow()): ChangeRecord {
  const diff = input.diff ?? (input.diffFile ? readFileSync(isAbsolute(input.diffFile) ? input.diffFile : join(root, input.diffFile), "utf8") : undefined);
  const { diffFile: _file, ...given } = input;
  return startChange(root, { ...given, ...(diff !== undefined ? { diff } : {}) }, now);
}

/** Where a Change stands: its record, whether its base moved (which makes it behind and voids its decisions), and its counts. */
export function changeStatus(root: string, id: string, _now = clockNow()): { change: ChangeRecord; behind?: string; count: ChangeCount } {
  const seen = look(root, id);
  return { ...seen, count: countChange(root, id) };
}

/** Takes the new base of a Change that is behind, and sends it back to the first decision it lost. */
export function changeRebase(root: string, id: string, now = clockNow()): ChangeRecord {
  return rebase(root, id, now);
}

/** Verify: the deterministic checks of the draft block, the judges' findings are listed as advice. In Spec mode it makes the Change ready. */
export async function changeVerify(session: ChangeSession, id: string): Promise<VerifyRecord> {
  changeCaps(session.root, id);
  return verifyChange(session, changeContext, id);
}

/**
 * The Result packet: everything the Change does after its loop, staged in a copy of the project and told in words, with its
 * hash. `fate` chooses what becomes of the hand code: absorbed (a backport), set aside or kept platform-only (a neutral Change).
 */
export async function changeResultPacket(session: ChangeSession, id: string, choice: ResultChoice = {}): Promise<{ text: string; hash: string; result: ResultObject; problems: string[] }> {
  changeCaps(session.root, id);
  return resultPacket(session, changeContext, id, choice);
}

/** The green light (0183): the flow's one approval, on the packet's hash; then the freeze, the code, G3 and G4, programs only. */
export async function changeGreenLight(session: ChangeSession, id: string, packetHash: string, options: ResultChoice & { key?: string } = {}): Promise<ChangeRecord> {
  changeCaps(session.root, id);
  // A subject that waits for an answer, or is parked, is not approved meanwhile (0053): a green light names every IR of its flow.
  const change = loadChange(session.root, id);
  for (const ir of change.irs ?? [change.ir]) if (ir) checkWaiting(session.root, ir, session.now?.() ?? clockNow());
  const { key, ...choice } = options;
  return giveGreenLight(session, changeContext, id, packetHash, { ...choice, ...keyed(actKey(session.root, key)) });
}

/** `ready`: G4 passes on the app, every decision holds and the base did not move; the Change is then done. Refused otherwise. */
export async function changeReady(session: ChangeSession, id: string): Promise<{ change: ChangeRecord; g4: GateResult[]; count: ChangeCount }> {
  return readyChange(session, changeContext, id);
}

/** The decisions and interactions of a Change, from its signed records and its log (R8). */
export function changeCount(root: string, id: string): ChangeCount {
  return countChange(root, id);
}

/** The three numbers of a Change: dollars, machine minutes, and people (decisions, interactions, human minutes). */
export function changeCost(root: string, id: string) {
  return costOfChange(root, id);
}

/**
 * The caps of a Change (6.2), the high-risk pair for a high-risk IR: past the soft one a person is asked, past the hard one
 * nothing more is spent. There is no cap unless the project sets one (OD-11): the running total is shown instead (S1-16).
 */
export function changeCaps(root: string, id: string): void {
  const ws = Workspace.load(root);
  const change = loadChange(root, id);
  const caps = capsOf(ws.config ?? undefined, (ws.file(change.ir)?.data["risk"] as Obj | undefined)?.["level"] === "high");
  if (!caps) return;
  const spent = runCostUsd(root, id);
  if (spent >= caps.hard) throw new ChangeStopped(`${id} spent $${spent.toFixed(2)}, past its hard cap of $${caps.hard}: it needs a person and spends nothing more`);
  if (spent >= caps.soft) throw new ChangeStopped(`${id} spent $${spent.toFixed(2)}, past its soft cap of $${caps.soft}: a person decides whether it goes on (raise budgets.change.soft in a copy to go on)`);
}

// M17: library delivery (stream s/m17-library). Added functions only; the command line and the RPC methods are the integrator's.

/** What the next release of a library must at least be, and why; an app's is the owner's choice (release cut with no --version). */
export function releasePropose(root: string, app?: string) {
  return targets.releasePropose(root, app);
}

/** The public surface of a library on a target, as api.json holds it (M17). */
export function librarySurfaceOf(root: string, app: string, target: string) {
  const ws = Workspace.load(root);
  const file = ws.file(app);
  if (!file || file.kind !== "composition") throw new Error(`there is no composition ${app}`);
  return librarySurface(ws, file, target);
}

/** How each target delivers a composition, and where it comes from: the brief, the config, or the default (M17). */
export function deliveryShow(root: string, app?: string): { app: string; targets: Record<string, { form: string; source: string; offered: boolean; brief?: string; config?: string }> } {
  const ws = Workspace.load(root);
  const name = defaultApp(ws, app);
  const file = name ? ws.file(name) : undefined;
  if (!file || file.kind !== "composition") throw new Error(app ? `there is no composition ${app}` : "the project has no composition, or more than one: name it");
  return {
    app: file.id,
    targets: Object.fromEntries(
      asArray<string>(file.data["app"]?.["targets"]).map((t) => {
        const c = deliveryChoice(ws, file, t);
        return [t, { form: c.form, source: c.source, offered: deliveryOf(ws, file, t) !== undefined, ...(c.brief ? { brief: c.brief } : {}), ...(c.config ? { config: c.config } : {}) }];
      }),
    ),
  };
}
