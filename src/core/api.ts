import { cpSync, existsSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { basename, isAbsolute, join } from "node:path";
import { ENGINE_ROOT } from "./ir/validate.js";
import { parse } from "yaml";
import { hasErrors, type Diagnostic } from "./diagnostics.js";
import { findApproval, loadApprovals } from "./gates/approvals.js";
import { answerFinding, decideFinding, loadFindings, type Finding } from "./gates/findings.js";
import { approve, bumpIr, freezeIr, runGate, writeViews } from "./gates/freeze.js";
import type { GateContext } from "./gates/gate.js";
import { buildVectors } from "./interpreter/vectors.js";
import { checkWorkspace } from "./ir/checks.js";
import { irHash } from "./ir/link.js";
import { writeLinks } from "./ir/link-write.js";
import type { Level } from "./ir/version.js";
import { ModelRunner } from "./model/runner.js";
import type { Exec } from "./generate/adapter.js";
import { generate } from "./generate/implement.js";
import { planTarget } from "./generate/plan.js";
import { readLock, summaryOf } from "./generate/write.js";
import { providerResolver } from "./model/providers.js";
import { ScriptedProvider } from "./model/scripted.js";
import type { Provider } from "./model/types.js";
import { graphProblems, ladderCount, projectDependencies, projectFile } from "./projections/graph.js";
import { toMermaid } from "./projections/mermaid.js";
import { closeQuestion, loadBrief, openQuestions } from "./spec/brief.js";
import { appendDecision } from "./spec/decisions.js";
import { interview } from "./spec/interview.js";
import { writeIr } from "./spec/writer.js";
import { Paths, listFiles, readLines } from "./store.js";
import { sha256, type Obj } from "./util.js";
import { Workspace } from "./workspace.js";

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
}

function stamp(date: Date): string {
  return date.toISOString().replace(/[-:]/g, "").replace(/\..*$/, "").replace("T", "-");
}

/** Builds what a gate needs to call models. Fails when the configuration is missing or names an unpinned model. */
export async function contextOf(session: Session): Promise<GateContext> {
  const now = session.now ?? (() => new Date());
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
    else provider = providerResolver(ws.config);
  }
  const runner = new ModelRunner({ root: session.root, config: ws.config, provider, runId: session.runId ?? `run-${stamp(now())}`, now, ...(session.sleep ? { sleep: session.sleep } : {}) });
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

function fail(message: string): never {
  throw new Error(message);
}

export async function irWrite(session: Session, briefId: string) {
  const ctx = await contextOf(session);
  const attempts = (Workspace.load(session.root).config!["limits"] as Obj)["writerAttempts"] as number;
  return writeIr(ctx.runner!, session.root, briefId, attempts);
}

export async function irFreeze(session: Session, id: string) {
  return freezeIr(await contextOf(session), id);
}

export function irBump(root: string, id: string, level: Level) {
  return bumpIr(root, id, level);
}

export async function gateRun(session: Session, gate: string, artifact: string) {
  return runGate(await contextOf(session), gate, artifact);
}

export async function gateApprove(session: Session, gate: string, artifact: string, by: string) {
  return approve(await contextOf(session), gate, artifact, by);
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

export function findingList(root: string, gate: string, artifact: string): { findings: Finding[] } {
  return { findings: loadFindings(root, gate, artifact) };
}

export function findingAnswer(root: string, gate: string, artifact: string, id: string, action: "accept" | "reject", evidence: string | undefined, now = new Date()) {
  return answerFinding(root, gate, artifact, id, action, evidence, now);
}

export function findingDecide(root: string, gate: string, artifact: string, id: string, action: "uphold" | "dismiss", by: string, reason: string, now = new Date()) {
  const log = gate === "G1" ? artifact : ((Workspace.load(root).file(artifact)?.data["log"] as string | undefined) ?? fail(`${artifact} names no decision log to record the decision in`));
  return decideFinding(root, gate, artifact, id, action, by, reason, log, now);
}

export function decisionAdd(root: string, log: string, decision: string, options: { supersedes?: string; by?: string; rejected?: string[] } = {}, now = new Date()): { id: string } {
  return { id: appendDecision(root, log, { decision, source: "spec", ...(options.rejected?.length ? { rejected: options.rejected } : {}), ...(options.supersedes ? { supersedes: options.supersedes } : {}), ...(options.by ? { by: options.by } : {}) }, now) };
}

export function questionClose(root: string, briefId: string, questionId: string, how: { answer?: string; by: string }, now = new Date()): { decision: string } {
  return { decision: closeQuestion(root, briefId, questionId, how, now) };
}

/** Stores a snapshot of a documentation page, so that a citation can be checked again without the web. */
export function sourceHash(root: string, path: string): { path: string; hash: string } {
  const full = isAbsolute(path) ? path : join(root, path);
  if (!existsSync(full)) throw new Error(`there is no file ${path}`);
  return { path, hash: sha256(readFileSync(full, "utf8")) };
}

/** Where everything stands: briefs, IR files, what waits for a person, and what the models have cost. */
export function status(root: string): Obj {
  const ws = Workspace.load(root);
  const paths = new Paths(root);
  const approvals = loadApprovals(root);
  const briefs = listFiles(join(paths.dir, "briefs"), ".brief.yaml").map((path) => {
    const id = basename(path, ".brief.yaml");
    const brief = loadBrief(root, id)!;
    return {
      id,
      hash: brief.hash,
      valid: brief.diagnostics.length === 0,
      g1: findApproval(root, "G1", id, brief.hash)?.id ?? null,
      openQuestions: brief.diagnostics.length === 0 ? openQuestions(root, brief).map((q) => ({ id: q["id"], closesAt: q["closesAt"], owner: q["owner"] })) : [],
    };
  });
  const irs = ws.files.map((file) => ({
    id: file.id,
    kind: file.kind,
    version: file.version,
    status: file.data["status"],
    hash: irHash(file.data),
    g2: approvals.find((a) => a.gate === "G2" && a.artifact === file.id && a.artifactHash === irHash(file.data))?.id ?? null,
    frozenVersions: (ws.frozen.get(file.id) ?? []).map((c) => c.version),
    ladder: ladderCount(file),
    openFindings: loadFindings(root, "G2", file.id).filter((f) => f.status !== "dismissed").length,
  }));
  const calls = listFiles(join(paths.dir, "runs"), ".jsonl").flatMap(readLines).filter((e) => e["event"] === "call");
  return {
    problems: ws.diagnostics.filter((d) => d.severity === "error").length,
    briefs,
    irs,
    models: {
      calls: calls.length,
      cached: calls.filter((c) => c["cached"]).length,
      costUsd: Number(calls.reduce((sum, c) => sum + (c["costUsd"] as number), 0).toFixed(6)),
    },
  };
}
export { registerProvider } from "./model/providers.js";

/** Generates the code of a target from the frozen IR files. */
export async function generateRun(session: Session, target: string, only?: string, exec?: Exec) {
  return generate(await contextOf(session), target, only, exec ?? session.exec);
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
export function generatePlan(root: string, target: string) {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  return { target, root: plan.root, units: summaryOf(ws, plan, lock) };
}
