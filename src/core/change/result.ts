import { Refused } from "../refused.js";
import { tempFolder } from "../random.js";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { nextGreenLight, recordGreenLight } from "../gates/approvals.js";
import { bumpIr, decisionsMark, freezeIr, packetOf, runGate } from "../gates/freeze.js";
import { findVerdict, recordVerdict } from "../gates/verdicts.js";
import type { GateContext, GateResult } from "../gates/gate.js";
import { codeHashOf } from "../gates/g3.js";
import { restoreDrift } from "../generate/drift.js";
import { Implementer, generate } from "../generate/implement.js";
import { planTarget } from "../generate/plan.js";
import { contentHash, readLock, writeLock } from "../generate/write.js";
import { adopt, decide } from "../hand/hand.js";
import { loadHand } from "../hand/record.js";
import { computeOracles } from "../interpreter/oracle.js";
import { irHash } from "../ir/link.js";
import { writeLinks } from "../ir/link-write.js";
import { applyAndRecord } from "../ir/operations.js";
import { levelBetween } from "../ir/version.js";
import { lintPacket } from "../packets/lint.js";
import { REFERENCES, renderPacket, type BehaviorPacket } from "../packets/behavior.js";
import { Words } from "../packets/words.js";
import { policyInputs, policyVerdict } from "../policy.js";
import { locksOf } from "../spec/scenarios.js";
import { Paths, appendText, writeText, writeYaml } from "../store.js";
import { asArray, hashOf, satisfies, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { changePath, irsOf, loadChange, saveChange, type ChangeRecord, type ResultRecord } from "../backport/change.js";
import { swapIn } from "../swap.js";
import { guard } from "./base.js";
import { Steps, cancellable, type ChangeSession, type Opener } from "./session.js";
import { HandEscalated, ProgramFailed, acceptedHand, failureQuestion } from "./failure.js";
import { crossFate } from "../backport/crossplatform.js";
import { ChangeStopped } from "../backport/loop.js";
import { clockNow } from "../clock.js";
import { refuseIfChanged, releaseFiles, setAside } from "../backport/hold.js";
import { refuseUnseen, storePacket } from "./packets.js";
import { applyTokenEdits } from "./token.js";
import { clarifiedOf, refuseOpen, unreadOf, type Clarified, type Provenance, type Unread } from "./clarified.js";

/**
 * The green light of a flow (0183, P-A): its one approval. What the flow does after its iteration (the drafts frozen with what
 * depends on them, the hand code absorbed, kept or set aside, both targets generated again, G3 of every IR whose code changed,
 * G4) is first staged in a copy of the project that is thrown away, and told in words. The person gives the green light on
 * its hash; then the same steps run again in a copy of the project, programs only, checked against what the packet named, and
 * the copy comes in whole (S1-02). The green light is the one approval record; G3's verdicts are programs' (S2-05).
 */

export type Fate = "absorbed" | "discarded" | "platform-only" | "none";

export interface ResultChoice {
  fate?: "absorbed" | "discarded" | "platform-only";
  reason?: string;
}

export interface FileFate {
  path: string;
  fate: "kept" | "start" | "reverted";
}

/** What a Result binds: the gates' hashes and the outcome. The text is made from it, and its hash is what the person signs. */
export interface ResultObject {
  change: string;
  mode: string;
  route: string;
  fate: Fate;
  reason?: string;
  target: string;
  intent: string | null;
  token: { token: string; before: Obj; after: Obj }[];
  g2: { artifact: string; title: string; version: string; artifactHash: string; packetHash: string }[];
  policy: { ir: string; version: string; verdict: string; failing: string[] }[];
  dependents: { ir: string; from: string; to: string }[];
  generated: Record<string, { model: number; programs: number }>;
  g3: { artifact: string; title: string; target: string; codeHash: string; packetHash?: string; tests: number; scenarios: number; findings: number }[];
  g4: { artifact: string; layers: [string, string][] }[];
  files: string[];
  /** What becomes of each file of the person's edit (S1-06): its bytes kept, used as the model's starting point, or reverted. */
  fates?: FileFate[];
  audit: string[];
  /** Verify on the drafts (0113), shown in the packet that approves their G2: its blocking checks passed, the judges' notes advise. */
  verify?: { hash: string; ok: boolean; blocking: number; advisory: number };
  /** What was clarified during iteration, each answer with where it came from (S2-04). */
  clarified: Clarified[];
  /** What no judge read in the files the green light freezes (S2-04, J-3, J-6). */
  unread: Unread[];
}

const NOTHING_AFTER = new Set(["platform-only", "discarded"]);

/** Which step the Change may take Result from, and why not. */
export function resultRefusal(change: ChangeRecord): string | undefined {
  if (change.status === "token" || change.status === "neutral" || change.status === "ready") {
    if ((change.mode === "spec" || change.mode === "create") && change.status === "ready" && !change.verify?.ok) return `${change.id} is a ${change.mode === "create" ? "creation" : "Spec Change"}: its draft goes to Result once Verify passed`;
    return undefined;
  }
  if (change.status === "disagree") return `${change.id} is disagree: code and intent disagree, and nothing is forced (4.3); answer its divergences or revise the draft`;
  if (change.mode === "spec" || change.mode === "create") return `${change.id} is ${change.status}: a ${change.mode === "create" ? "creation" : "Spec Change"} goes to Result once Verify passed on its drafts`;
  if (["open", "intent", "scenarios", "behavior", "revised", "diverged"].includes(change.status)) return `${change.id} is ${change.status}: a backport goes to Result only after its checks on the code passed (4.3)`;
  return `${change.id} is ${change.status}: there is no Result to give`;
}

export function fateOf(change: ChangeRecord, choice: ResultChoice): { fate: Fate; reason?: string } {
  if (change.mode === "spec" || change.mode === "create" || change.files.length === 0) {
    if (choice.fate) throw new Error(`${change.id} has no code a person wrote: there is no fate to choose`);
    return { fate: "none" };
  }
  if (change.status === "token") {
    if (choice.fate) throw new Error(`${change.id} is a token Change: the person's edit is the token's new value, nothing to choose`);
    return { fate: "none" };
  }
  if (change.status === "ready") {
    if (choice.fate === "platform-only") throw new Error(`refused: ${change.id} changes what the specification says; a platform-only outcome is for an edit the frozen specification already holds (a neutral Change)`);
    if (choice.fate === "discarded") throw new Error(`refused: ${change.id} is backported; its edit is absorbed by the specification`);
    return { fate: "absorbed" };
  }
  // A neutral Change: the code changes nothing the specification sees. Kept only on this platform, or set aside; what the person
  // answered to the cross-platform proposal is the default (S2-07).
  if (!choice.fate) {
    const crossed = crossFate(change);
    if (crossed) return crossed;
  }
  if (choice.fate === "platform-only") {
    const reason = choice.reason ?? "neutral";
    if (!["neutral", "platform-quirk"].includes(reason)) throw new Error(`refused: a platform-only outcome has the reason neutral or platform-quirk, not ${reason}`);
    return { fate: "platform-only", reason };
  }
  if (choice.fate === "absorbed") throw new Error(`refused: ${change.id} changes nothing the specification says; there is nothing to absorb`);
  return { fate: "discarded" };
}

/** The freeze of a draft in the staging copy, as `freeze` writes it, with the ID its green light will have. Never in the project. */
function stageFreeze(root: string, irId: string, greenLight: string, now: Date): void {
  const ws = Workspace.load(root);
  const file = ws.file(irId)!;
  const paths = new Paths(root);
  const oracles = computeOracles(ws, file);
  const text = applyAndRecord(root, file.path, { kind: "set", by: "freeze", set: [{ path: ["status"], value: "frozen" }, { path: ["frozen"], value: { hash: irHash(file.data), approval: greenLight, at: now.toISOString() } }, ...(file.kind === "feature" ? locksOf(file) : [])] }, { at: now });
  writeText(join(root, file.path), text);
  writeText(paths.frozen(irId, file.version), text);
  const tests = paths.tests(irId, file.version);
  for (const [kind, bytes] of Object.entries(oracles)) writeText(join(tests, `${kind}.json`), bytes);
  if (file.kind === "feature") writeYaml(join(tests, "scenarios.yaml"), { ir: irId, version: file.version, irHash: irHash(file.data), scenarios: asArray(file.data["scenarios"]) }, "Acceptance scenarios, frozen with their IR. Written by the engine.");
}

const firstProblem = (r: GateResult): string => {
  const layer = r.layers.find((l) => l.status === "fail") ?? r.layers.at(-1);
  const d = layer?.diagnostics.find((x) => x.severity === "error");
  const f = layer?.findings.find((x) => x.severity === "blocking");
  return `${layer?.name ?? "no layer"}${d ? `: ${d.ruleId} ${d.message}` : f ? `: ${f.message}` : ""}`;
};

interface Applying {
  /** Writes what the Result froze so far into the flow's record (S1-03). */
  persist: (made: readonly string[]) => void;
  /** The change whose Result this is: its own hold does not refuse its freezes (S1-09). */
  change: string;
  key?: string | undefined;
  /** The green light being applied: what the freezes and G3's verdicts name. */
  greenLight: string;
  expected: ResultObject;
  verdicts: string[];
}

/** One G2 and its freeze: staged (the packet and the policy's verdict, then a freeze in the copy), or applied (green-lit and frozen). */
async function freezeStep(ctx: GateContext, irId: string, out: ResultObject, made: string[], steps: Steps, applying?: Applying): Promise<void> {
  steps.next(`G2 and the freeze of ${irId}`, "g2");
  const version = Workspace.load(ctx.root).file(irId)!.version;
  if (!applying) {
    const result = await steps.guard(runGate(ctx, "G2", irId));
    if (result.status !== "needs-human" || !result.packet) throw new ProgramFailed(`G2 on ${irId} is ${result.status} (${firstProblem(result)}): the green light is not asked before G2 waits only for it`);
    const ws = Workspace.load(ctx.root);
    const file = ws.file(irId)!;
    // The scenarios a person confirmed in this flow's rounds are what was shown (0183: confirmed, not signed).
    const confirmed = new Set(loadChange(ctx.root, out.change).rounds.flatMap((r) => r.behavior?.scenarios ?? []));
    const verdict = policyVerdict(policyInputs(ws, file, result, confirmed), { approval: null, at: ctx.now().toISOString() });
    out.g2.push({ artifact: irId, title: String(file.data["title"] ?? irId), version, artifactHash: result.artifactHash, packetHash: hashOf(result.packet) });
    out.policy.push({ ir: irId, version, verdict: verdict.verdict, failing: verdict.conditions.filter((c) => c.holds !== "holds").map((c) => `${c.id} ${c.title}${c.holds === "unmeasured" ? " (not measured)" : ""}`) });
    if (result.packet["kind"] === "behavior") out.audit.push(auditOf(renderPacket(result.packet as unknown as BehaviorPacket)));
    stageFreeze(ctx.root, irId, nextGreenLight(ctx.root, out.change), ctx.now());
  } else {
    const expected = applying.expected.g2.find((g) => g.artifact === irId);
    if (!expected) throw new ResultVoid(`G2 of ${irId} is not in the packet the green light was given on`);
    const { result, packetHash } = await packetOf(ctx, "G2", irId);
    if (result.status !== "pass" || result.approval !== applying.greenLight || result.artifactHash !== expected.artifactHash || packetHash !== expected.packetHash) throw new ResultVoid(`G2 of ${irId} is not what the green light's packet named (${result.status}, ${result.artifactHash.slice(0, 19)})`);
    const frozen = await freezeIr(ctx, irId, applying.change);
    if (!frozen.frozen) throw new ProgramFailed(`${irId} did not freeze: ${firstProblem(frozen.result)}`);
  }
  made.push(`${irId}@${version}`);
  // What the Result froze is the flow's own work as soon as it is frozen, on disk: a read during the Result, or a crash,
  // never takes it for a move of the base (S1-03, C-4).
  applying?.persist(made);
}

/** The body of the draft's behavior packet, its headings one level down, without its references (they are this packet's). */
function auditOf(text: string): string {
  const end = text.indexOf(`\n${REFERENCES}`);
  return (end >= 0 ? text.slice(0, end) : text).replace(/^(#+) /gm, "$1## ").trim();
}

export class ResultVoid extends ProgramFailed {}

/** The person's code of a backport, absorbed: the unit it is in starts again from it (minimal diff); a unit the new IR leaves alone gets the engine's bytes back. */
function absorb(root: string, target: string, files: readonly string[]): FileFate[] {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  const fates: FileFate[] = [];
  for (const path of files) {
    const unit = plan.units.find((u) => u.path === path);
    const entry = lock.files[path];
    // A file whose unit the specification did not change goes back to the engine's bytes: the edit is not kept (S1-06, C-6).
    if (!unit || unit.writer !== "model" || !entry || !existsSync(join(root, plan.root, path)) || (entry.validatedUnder ?? entry.input) === unit.key) {
      fates.push({ path, fate: "reverted" });
      continue;
    }
    lock.files[path] = { ...entry, content: contentHash(lock, plan, readFileSync(join(root, plan.root, path), "utf8")) };
    fates.push({ path, fate: "start" });
  }
  writeLock(ws, plan, lock);
  restoreDrift(root, target, files);
  return fates;
}

/** In the staging copy only: the person's bytes stand as the file of the lock, so the code hash G3 will approve can be computed. */
function standIn(root: string, target: string, files: readonly string[]): void {
  const ws = Workspace.load(root);
  const plan = planTarget(ws, target);
  const lock = readLock(ws, plan);
  for (const path of files) {
    const entry = lock.files[path];
    if (entry && existsSync(join(root, plan.root, path))) lock.files[path] = { ...entry, content: contentHash(lock, plan, readFileSync(join(root, plan.root, path), "utf8")) };
  }
  writeLock(ws, plan, lock);
}

/** Every step after the loop, on the context's root: staged in a copy, or applied in the project. */
async function carry(ctx: GateContext, change: ChangeRecord, fate: Fate, reason: string | undefined, steps: Steps, applying?: Applying, made: string[] = []): Promise<{ out: ResultObject; made: string[] }> {
  const root = ctx.root;
  const ws0 = Workspace.load(root);
  const targets = asArray<string>(ws0.config?.["targets"]);
  const route = change.mode === "spec" ? "spec" : change.mode === "create" ? "create" : change.status === "token" ? "token" : fate === "platform-only" ? "platform-only" : fate === "discarded" ? "neutral" : "backport";
  const out: ResultObject = { change: change.id, mode: change.mode ?? "code", route, fate, ...(reason ? { reason } : {}), target: change.target, intent: change.intent?.text ?? change.given ?? null, token: change.token?.edits ?? [], g2: [], policy: [], dependents: [], generated: {}, g3: [], g4: [], files: change.files, audit: [], ...(change.verify ? { verify: { hash: change.verify.hash, ok: change.verify.ok, blocking: change.verify.blocking.length, advisory: change.verify.advisory.length } } : {}) , clarified: [], unread: [] };

  // The drafts, in the order they freeze, then what depends on the Change's IR out of its range.
  for (const irId of irsOf(change)) if (Workspace.load(root).file(irId)?.data["status"] !== "frozen") await freezeStep(ctx, irId, out, made, steps, applying);
  let ws = Workspace.load(root);
  const now = ws.file(change.ir)!;
  if (change.from !== "" && now.version !== change.from) {
    const level = levelBetween(change.from, now.version) === "major" ? "major" : "minor";
    for (const dependent of ws.dependents(change.ir).filter((d) => !irsOf(change).includes(d.id))) {
      const at = asArray<Obj>(dependent.data["requires"]).findIndex((r) => r["ir"] === change.ir);
      const requirement = asArray<Obj>(dependent.data["requires"])[at]!;
      if (dependent.data["status"] === "frozen" && requirement["snapshot"]?.["version"] === now.version) continue;
      steps.next(`a new version of ${dependent.id} that requires ${change.ir} ${now.version}`, "dependents");
      const from = dependent.version;
      if (dependent.data["status"] === "frozen") bumpIr(root, dependent.id, level);
      ws = Workspace.load(root);
      const draft = ws.file(dependent.id)!;
      if (!satisfies(now.version, String(requirement["version"]))) writeText(join(root, draft.path), applyAndRecord(root, draft.path, { kind: "set", by: "link", set: [{ path: ["requires", at, "version"], value: `^${now.version}` }] }));
      writeLinks(root);
      out.dependents.push({ ir: dependent.id, from, to: Workspace.load(root).file(dependent.id)!.version });
      await freezeStep(ctx, dependent.id, out, made, steps, applying);
      ws = Workspace.load(root);
    }
  }

  // A token's new value, in the token file: the other platform follows from it.
  if (change.token) applyTokenEdits(root, change.token);

  // The person's code, and what becomes of each file of it (S1-06): kept, the model's starting point, or reverted.
  if (fate === "absorbed") out.fates = absorb(root, change.target, change.files);
  else if (fate === "discarded") {
    restoreDrift(root, change.target, change.files);
    out.fates = change.files.map((path) => ({ path, fate: "reverted" }));
  } else if (fate === "platform-only") {
    out.fates = change.files.map((path) => ({ path, fate: "kept" }));
    if (!applying) standIn(root, change.target, change.files);
    else for (const path of change.files) await adopt(ctx, change.target, path, { rung: "unit", reason: reason!, key: applying.key });
  }

  // Both targets written again from the specification, unless nothing in it changed.
  if (!NOTHING_AFTER.has(fate)) {
    for (const target of targets) {
      steps.next(`the code of ${target}`, "generate");
      const started = performance.now();
      let result = await steps.guard(generate(ctx, target, undefined, ctx.exec));
      // Code people own that the new code would rewrite (S2-05, T2): what a person accepted, the copy takes, and generation runs
      // again; anything else is a question for its owner.
      const escalations = result.irs.flatMap((o) => o.escalations ?? []);
      if (escalations.length > 0) {
        const accepted = acceptedHand(change);
        const open = escalations.filter((e) => !accepted.has(`${target}:${e.path}`));
        if (open.length > 0) {
          const records = loadHand(root, target).files;
          throw new HandEscalated(open.map((e) => ({ target, path: e.path, kind: e.kind, problems: records[e.path]?.escalation?.problems ?? [] })));
        }
        for (const e of escalations) {
          const q = change.questions.find((x) => x.by === "failure" && x.hand?.target === target && x.hand.path === e.path && x.answer !== undefined)!;
          await decide(ctx, target, e.path, "accept", undefined, { kind: "hand-decision", target, path: e.path, choice: "accept", change: change.id, question: q.id, answer: q.answer!, at: q.answeredAt ?? ctx.now().toISOString() });
        }
        result = await steps.guard(generate(ctx, target, undefined, ctx.exec));
      }
      ctx.runner?.record({ event: "generate", target, change: change.id, staged: !applying, ok: result.ok, durationMs: Math.round(performance.now() - started) });
      if (!result.ok) throw new ProgramFailed(`the code of ${target} could not be written again: ${result.irs.filter((o) => o.status !== "done").map((o) => `${o.ir} ${o.status}`).join(", ")}`);
      const units = result.irs.flatMap((o) => o.units);
      out.generated[target] = { model: units.filter((u) => u.how === "model" || u.how === "cache" || u.how === "repair").length, programs: planTarget(Workspace.load(root), target).units.filter((u) => u.writer !== "model").length };
    }
  }

  // G3 of every IR whose code has no approval for what is on disk now.
  for (const target of fate === "platform-only" || fate === "discarded" ? [change.target] : targets) {
    const implementer = new Implementer(ctx, target, ctx.exec);
    const lock = readLock(implementer.ws, implementer.plan);
    for (const file of implementer.plan.files) {
      const artifact = `${file.id}@${target}`;
      const units = [...implementer.plan.units.filter((u) => !u.ir), ...implementer.unitsOf(file.id)];
      const hash = codeHashOf(root, units, lock, file, target, implementer.plan.pack);
      if (findVerdict(root, artifact, hash)) continue;
      steps.next(`G3 of ${artifact}`, "g3");
      if (!applying) {
        const result = await steps.guard(runGate(ctx, "G3", artifact));
        if (fate !== "platform-only" && (result.status !== "pass" || !result.packet)) throw new ProgramFailed(`G3 on ${artifact} is ${result.status} (${firstProblem(result)}): the green light is not asked for code whose checks do not pass`);
        const traced = (result.packet?.["traced"] ?? {}) as Obj;
        const codeHash = fate === "platform-only" ? hash : result.artifactHash;
        // A platform-only outcome is staged with a stand-in of the person's code, adopted only when applied: its packet differs,
        // so the green light binds its code's hash alone, as it binds what a person keeps (S1-06).
        out.g3.push({ artifact, title: String(file.data["title"] ?? file.id), target, codeHash, ...(result.packet && fate !== "platform-only" ? { packetHash: hashOf(result.packet) } : {}), tests: (traced["tests"] as number | undefined) ?? 0, scenarios: (traced["scenarios"] as number | undefined) ?? 0, findings: asArray(result.packet?.["findings"]).length });
        // In the staging copy only: the verdict G3 will have, so that G4 reads the code as a flow's (the copy is thrown away).
        if (result.status === "pass" && result.packet) recordVerdict(root, { artifact, codeHash, packetHash: hashOf(result.packet), greenLight: nextGreenLight(root, out.change), change: out.change, at: ctx.now().toISOString() });
      } else {
        const expected = applying.expected.g3.find((g) => g.artifact === artifact);
        if (!expected) throw new ResultVoid(`G3 of ${artifact} is not in the green light's packet: its code is ${hash.slice(0, 19)} and has no verdict, which the staging did not find; the code is not what it showed`);
        const { result, packet, packetHash } = await packetOf(ctx, "G3", artifact);
        if (result.status !== "pass" || !packet || result.artifactHash !== expected.codeHash || (expected.packetHash !== undefined && packetHash !== expected.packetHash)) throw new ResultVoid(`G3 of ${artifact} is not what the green light's packet named (${result.status}, code ${result.artifactHash.slice(0, 19)})`);
        applying.verdicts.push(recordVerdict(root, { artifact, codeHash: result.artifactHash, packetHash: packetHash!, greenLight: applying.greenLight, change: applying.change, at: ctx.now().toISOString() }).id);
      }
    }
  }

  // G4, staged: the app integrates, both targets observe the same, and the code of each IR has its G3 verdict.
  if (!applying && fate !== "platform-only") {
    for (const composition of Workspace.load(root).files.filter((f) => f.kind === "composition" && f.data["status"] === "frozen")) {
      steps.next(`G4 of ${composition.id}`, "g4");
      const g4 = await steps.guard(runGate(ctx, "G4", composition.id));
      out.g4.push({ artifact: composition.id, layers: g4.layers.map((l) => [l.name, l.status] as [string, string]) });
      if (g4.status === "fail") throw new ProgramFailed(`G4 on ${composition.id} is fail (${firstProblem(g4)}): the green light is not asked for an app that does not integrate`);
    }
  }
  steps.end();
  return { out, made };
}

const COPY_SKIP = /\/(\.git|\.sherpa\/runs|\.sherpa\/cache\/build|\.swiftpm|\.build|build|\.gradle|DerivedData)$/;

/** Stages the Result in a copy; the caches and the run log of the staging come back to the project, nothing else. */
async function staged(session: ChangeSession, open: Opener, change: ChangeRecord, fate: Fate, reason: string | undefined): Promise<ResultObject> {
  // What was clarified is read from the project's records before the copy runs: the copy's run changes none of them (S2-04).
  const ws = Workspace.load(session.root);
  const clarified = clarifiedOf(session.root, change, ws, session.now?.() ?? clockNow());
  const copy = tempFolder(join(tmpdir(), "sherpa-result-"));
  try {
    cpSync(session.root, copy, { recursive: true, filter: (from) => !COPY_SKIP.test(from) });
    // The flow's own files are its Result's to write: what it held is let go in the copy (S1-05).
    releaseFiles(copy, change);
    setAside(copy, change);
    const ctx = await open({ ...session, root: copy, runId: change.id });
    const exec = cancellable(ctx.exec, session.signal);
    const steps = new Steps(session, change.id, "result-packet", 6, copy);
    try {
      const out = (await carry({ ...ctx, ...(exec ? { exec } : {}) }, change, fate, reason, steps)).out;
      return { ...out, clarified, unread: unreadOf(ws, out.g2.map((g) => g.artifact)) };
    } finally {
      bringBack(session.root, copy, change.id, { staged: true });
    }
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

/** What a copy's run gives back to the project whatever the outcome: the caches of units and calls, and its run log. */
function bringBack(root: string, copy: string, id: string, mark: Obj): void {
  for (const part of ["units", "calls"]) {
    const from = join(copy, ".sherpa", "cache", part);
    if (existsSync(from)) cpSync(from, join(root, ".sherpa", "cache", part), { recursive: true });
  }
  const log = join(copy, ".sherpa", "runs", `${id}.jsonl`);
  if (existsSync(log)) {
    const lines = readFileSync(log, "utf8").split("\n").filter((l) => l.trim() !== "").map((l) => JSON.stringify({ ...(JSON.parse(l) as Obj), ...mark }));
    if (lines.length > 0) {
      appendText(new Paths(root).run(id), `${lines.join("\n")}\n`);
    }
  }
}

/** The packet in words, made from the object the person signs. Identifiers and hashes are in its references only. */
export function resultText(root: string, change: ChangeRecord, r: ResultObject): string {
  const ws = Workspace.load(root);
  const both = asArray<string>(ws.config?.["targets"]);
  const lines = [`# The result of the change ${change.id}`, ""];
  const intent = change.intent?.text.split("\n").at(-1);
  lines.push(r.route === "token" ? "**What you changed.** The value of a design token, on one platform; the others follow from it." : intent ? `**What you intended.** ${intent}` : "**What you intended.** Nothing was said.", "");
  lines.push("## What the change does", "");
  if (r.token.length > 0) for (const t of r.token) lines.push(`- A token of the design changes: ${tokenWords(t.before)} becomes ${tokenWords(t.after)}. The specification does not change.`);
  if (r.audit.length > 0) lines.push(...r.audit);
  if (r.route === "neutral" || r.route === "platform-only") lines.push("- Nothing a user sees changes: the frozen specification, its scenarios and its walks hold on the edited code.");
  lines.push("");
  if (r.verify) lines.push(`- Verify ${r.verify.ok ? "passed" : "did not pass"} on the draft: the checks a program makes ${r.verify.blocking === 0 ? "found nothing that blocks" : `found ${r.verify.blocking} thing(s) that block`}${r.verify.advisory > 0 ? `, and the reviewers left ${r.verify.advisory} note(s) that advise` : ""}.`, "");
  lines.push("## What was clarified", "");
  if (r.clarified.length === 0) lines.push("Nothing was asked during the flow.");
  for (const c of r.clarified) lines.push(`- ${clarifiedWords(c)}`);
  lines.push("");
  lines.push("## What the green light does", "");
  if (r.g2.length > 0) lines.push(`- The specification is frozen: ${r.g2.map((g) => `${g.title}, version ${g.version}`).join("; then ")}.`);
  for (const d of r.dependents) lines.push(`- What depends on it gets a new version that requires it: ${titleOf(ws, d.ir)}, from ${d.from} to ${d.to}.`);
  const targets = Object.keys(r.generated);
  if (targets.length > 0) lines.push(`- The code is written again on ${targets.length === both.length && both.length > 1 ? "both targets" : targets.join(" and ")}: ${targets.map((t) => `${t}, ${r.generated[t]!.model} file(s) written by a model and ${r.generated[t]!.programs} by programs`).join("; ")}.`);
  for (const g of r.g3) lines.push(`- The code of ${g.title} on ${g.target} passes its checks: ${g.tests} test(s) passed, ${g.scenarios} scenario(s) traced${g.findings > 0 ? `, ${g.findings} note(s) of the reviewer` : ""}.`);
  if (r.fate === "absorbed") {
    const start = (r.fates ?? []).filter((f) => f.fate === "start").length;
    const reverted = (r.fates ?? []).filter((f) => f.fate === "reverted").length;
    if (start > 0) lines.push(`- Your edit on ${change.target} is absorbed: ${start === 1 ? "its file is" : `${start} of its files are`} written again from the specification, starting from what you wrote.`);
    if (reverted > 0) lines.push(`- ${reverted === 1 ? "One file" : `${reverted} files`} of your edit on ${change.target} ${reverted === 1 ? "goes" : "go"} back to the engine's file: the specification does not change what ${reverted === 1 ? "it does" : "they do"}, and what you wrote in ${reverted === 1 ? "it" : "them"} is not kept.`);
  }
  if (r.fate === "platform-only") lines.push(`- Your edit is kept only on ${change.target}, as code a person owns, for the reason ${r.reason === "platform-quirk" ? "of a quirk of the platform" : "that it changes nothing a user sees"}. The specification does not change and no other platform is written again.`);
  if (r.fate === "discarded") lines.push(`- Your edit on ${change.target} is set aside: the engine's file comes back, and nothing else changes.`);
  for (const g of r.g4) lines.push(`- The app integrates: ${g.layers.filter(([, s]) => s === "pass").map(([n]) => n).join(", ")} hold; ${g.layers.some(([, s]) => s === "needs-human") ? `${g.layers.filter(([, s]) => s === "needs-human").map(([n]) => n).join(", ")} still waits for a person` : "nothing waits"}.`);
  lines.push("", "After the green light only programs run. If you do not give it, nothing is frozen or written, and the flow stays where it is.", "");
  lines.push("## The policy", "");
  if (r.policy.length === 0) lines.push("Nothing is frozen, so the policy has nothing to say.");
  for (const p of r.policy) lines.push(`- In shadow it would ${p.verdict === "attest" ? "attest this freeze" : p.verdict === "refuse" ? "not attest this freeze" : "not be able to say"}${p.failing.length > 0 ? `; it does not hold: ${p.failing.join("; ")}` : ""}. It decides nothing yet: you do.`);
  lines.push("");
  lines.push("## What no judge read", "");
  if (r.unread.length === 0) lines.push("A judge read every part of what is frozen.");
  for (const u of r.unread) {
    if (u.composition) lines.push(`- ${titleOf(ws, u.ir)} puts the app together. No judge reads that: the checks a program makes are its only review.`);
    if (u.noOrigin.length > 0) lines.push(`- ${u.noOrigin.length === 1 ? "One part" : `${u.noOrigin.length} parts`} of ${titleOf(ws, u.ir)} ${u.noOrigin.length === 1 ? "names" : "name"} no origin, so no judge traced ${u.noOrigin.length === 1 ? "it" : "them"} to a decision.`);
  }
  lines.push("");
  lines.push(REFERENCES, "", "```json", JSON.stringify({ change: r.change, ir: change.ir, route: r.route, fate: r.fate, files: r.files, ...(r.fates ? { fates: r.fates } : {}), g2: r.g2.map((g) => ({ artifact: g.artifact, version: g.version, artifactHash: g.artifactHash, packetHash: g.packetHash })), dependents: r.dependents, g3: r.g3.map((g) => ({ artifact: g.artifact, code: g.codeHash })), token: r.token, g4: r.g4, clarified: r.clarified.map((c) => ({ ref: c.ref, by: c.by, provenance: c.provenance })), unread: r.unread }, null, 2), "```", "");
  return lines.join("\n");
}

const titleOf = (ws: Workspace, id: string): string => String(ws.file(id)?.data["title"] ?? id);

/** Where an answer came from, in words (S2-04). */
function provenanceWords(p: Provenance): string {
  switch (p.kind) {
    case "person":
      return "a person's answer";
    case "brief":
      return "a statement of the brief";
    case "rule":
      return "a rule of the team";
    case "convention":
      return "a convention of the team";
    case "decision":
      return "the decision log";
    case "pack":
      return "the platform's pack";
    case "program":
      return "a program's check";
    case "default":
      return "the default, taken as an assumption";
  }
}

/**
 * One clarified item in words. A judge's question names parts of the specification by ID, so the packet says only what became of
 * it; the question itself is in the references (packet/language).
 */
function clarifiedWords(c: Clarified): string {
  const from = `(from ${provenanceWords(c.provenance)})`;
  if (c.by === "verifier" || c.by === "risk" || c.by === "probe") return `A reviewer of the specification asked about one of its parts: ${c.answer.startsWith("The IR stays") ? "it stays as it is" : "it was changed"} ${from}.`;
  return `${c.question} ${c.answer.trim()} ${from}`;
}

function tokenWords(value: Obj): string {
  const parts: string[] = [];
  const d = (v: Obj | undefined) => (v ? `${v["value"]} ${v["unit"] === "s" ? "seconds" : "milliseconds"}` : "");
  if (value["duration"]) parts.push(`a duration of ${d(value["duration"] as Obj)}`);
  if (value["delay"]) parts.push(`a delay of ${d(value["delay"] as Obj)}`);
  if (value["timingFunction"]) parts.push(`the easing curve ${asArray<number>(value["timingFunction"]).join(" ")}`);
  return parts.join(" and ");
}

/**
 * A program that failed in the staging of the green light's packet, or after the green light, returns the flow to iteration with
 * a question (S2-05): nothing in the project changed, and the person says what changes. A refusal, a cancellation, a base that
 * moved or a stop on purpose is no program's failure, and goes on as it was.
 */
function failedAfter(root: string, id: string, stage: "staging" | "apply", error: unknown, now: Date): unknown {
  if (!(error instanceof ProgramFailed)) {
    // Not a program's failure: the flow stays where it was. An apply that stopped says so in the flow's record (S1-02).
    if (stage === "apply") {
      const latest = loadChange(root, id);
      latest.outcome = `the green light was not applied, and nothing in the project changed: ${error instanceof Error ? error.message : String(error)}`;
      saveChange(root, latest);
    }
    return error;
  }
  const q = failureQuestion(root, id, stage, error.message, now, error instanceof HandEscalated ? error.escalated : []);
  return new ChangeStopped(`${id}: ${stage === "apply" ? "the green light was not applied" : "the green light's packet was not staged"}, and nothing in the project changed; ${q.id} asks a person what should change: ${error.message}`);
}

/** The hash a person signs: the object without what only says when. */
export const resultHash = (r: ResultObject): string => hashOf(r);

/** Shows the Result: stages it and gives the packet in words and its hash. Nothing in the project changes but its caches and run log. */
export async function resultPacket(session: ChangeSession, open: Opener, id: string, choice: ResultChoice): Promise<{ text: string; hash: string; result: ResultObject; problems: string[] }> {
  const now = session.now?.() ?? clockNow();
  const change = guard(session.root, id, now);
  const refused = resultRefusal(change);
  if (refused) throw new Error(refused);
  refuseIfChanged(session.root, change);
  // The green light is never proposed with an open question (S2-04).
  refuseOpen(session.root, change, Workspace.load(session.root), now);
  const { fate, reason } = fateOf(change, choice);
  let result: ResultObject;
  try {
    result = await staged(session, open, change, fate, reason);
  } catch (error) {
    throw failedAfter(session.root, id, "staging", error, now);
  }
  const text = resultText(session.root, change, result);
  const ws = Workspace.load(session.root);
  const file = ws.file(change.ir);
  const problems = lintPacket(text, file ? new Words(ws, file).ids : []).map((p) => `line ${p.line}: ${p.what} ${p.text}`);
  const latest = loadChange(session.root, id);
  latest.shown = { ...(latest.shown ?? {}), result: now.toISOString() };
  saveChange(session.root, latest);
  // What the person is shown is kept, by its hash, with the flow (S1-12).
  storePacket(session.root, id, resultHash(result), text, result);
  return { text, hash: resultHash(result), result, problems };
}

/**
 * The green light (0183): the person gives it on the hash of the packet they were shown; the engine stages it again (with the
 * caches of the first staging, no model is called again) and refuses another hash; then it records the green light and applies
 * every step, programs only, in a copy that comes in whole.
 */
export async function giveGreenLight(session: ChangeSession, open: Opener, id: string, hash: string, choice: ResultChoice & { key?: string }): Promise<ChangeRecord> {
  const now = session.now?.() ?? clockNow();
  const change = guard(session.root, id, now);
  const refused = resultRefusal(change);
  if (refused) throw new Error(refused);
  refuseIfChanged(session.root, change);
  refuseUnseen(session.root, id, hash);
  refuseOpen(session.root, change, Workspace.load(session.root), now);
  const { fate, reason } = fateOf(change, choice);
  // Staged again under the green light: a program that fails here fails after the person gave it (S2-05).
  let shown: ResultObject;
  try {
    shown = await staged(session, open, change, fate, reason);
  } catch (error) {
    throw failedAfter(session.root, id, "apply", error, now);
  }
  if (resultHash(shown) !== hash) throw new Refused("packet/stale", `packet/stale: the green light's packet of ${id} is ${resultHash(shown)}, not ${hash}: what you were shown is not what it is now; its packet is staged again with "flow next"`);
  const from = change.status;
  // The whole flow is applied in a copy of the project; only when every step passed do its files come into the project, in
  // one journaled swap. A flow that fails anywhere leaves the project as it was, its green light included (S1-02, P-A, P-B).
  const copy = tempFolder(join(tmpdir(), "sherpa-apply-"));
  try {
    cpSync(session.root, copy, { recursive: true, filter: (path) => !COPY_SKIP.test(path) });
    // The one approval of the flow, by any person (P-A, P-C): it names what it freezes, by the hashes shown (0183).
    const brief = change.confirmed?.brief;
    const decisions = decisionsMark(copy, change.ir);
    const lit = recordGreenLight(copy, id, shown as unknown as Obj, { irs: shown.g2.map((g) => ({ ir: g.artifact, version: g.version, hash: g.artifactHash })), targets: Object.keys(shown.generated), ...(brief ? { brief: { id: brief.id, hash: brief.hash } } : {}), ...(decisions ? { decisions } : {}) }, choice.key, now);
    const record: ResultRecord = { hash, by: lit.by, at: lit.at, ...(lit.author ? { author: lit.author } : {}), ...(lit.signer ? { signer: lit.signer, signature: lit.signature! } : {}), fate, ...(reason ? { reason } : {}), greenLight: lit.id, approvals: [lit.id], verdicts: [], frozen: [], applied: false };
    const signedRecord: ChangeRecord = { ...change, result: record, ...(shown.route !== "spec" ? { route: shown.route as NonNullable<ChangeRecord["route"]> } : {}) };
    saveChange(copy, signedRecord);
    releaseFiles(copy, change);
    const aside = setAside(copy, change);
    const ctx = await open({ ...session, root: copy, runId: id });
    const exec = cancellable(ctx.exec, session.signal);
    // Nothing is the flow's own work in the project before the swap: the record comes in with the files it describes.
    const applying: Applying = { change: id, key: choice.key, greenLight: lit.id, expected: shown, verdicts: [], persist: () => undefined };
    const steps = new Steps(session, id, "result", 6, copy);
    const made: string[] = [];
    try {
      await carry({ ...ctx, ...(exec ? { exec } : {}) }, { ...change, status: from }, fate, reason, steps, applying, made);
    } catch (error) {
      throw failedAfter(session.root, id, "apply", error, now);
    } finally {
      bringBack(session.root, copy, id, { applied: true });
    }
    // The person's code as it was, kept with the flow (committed): what the Result did to it can always be undone by hand.
    if (change.target) {
      const plan = planTarget(Workspace.load(session.root), change.target);
      for (const path of change.files) {
        const from = join(session.root, plan.root, path);
        if (!existsSync(from)) continue;
        const to = join(copy, ".sherpa", "changes", id, "before-apply", plan.root, path);
        mkdirSync(dirname(to), { recursive: true });
        copyFileSync(from, to);
      }
    }
    const latest = loadChange(copy, id);
    latest.result = { ...record, verdicts: applying.verdicts, frozen: made, applied: true };
    latest.made = [...new Set([...(latest.made ?? []), ...made])];
    latest.status = "result";
    latest.outcome = `green light: ${fate === "none" ? (shown.route === "token" ? "a token's value" : "the specification") : fate}; one approval, ${applying.verdicts.length} verdict(s) of G3's programs`;
    latest.ladder = [...(latest.ladder ?? []), ...(shown.route === "platform-only" ? [{ rung: "platform-only", outcome: "taken" as const }] : shown.route === "backport" ? [{ rung: "backport", outcome: "taken" as const }] : [])];
    saveChange(copy, latest);
    aside.putBack(session.root);
    swapIn(session.root, copy, id, [relative(session.root, changePath(session.root, id))]);
    return loadChange(session.root, id);
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}
