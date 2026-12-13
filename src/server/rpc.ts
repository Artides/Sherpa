import * as api from "../core/api.js";
import type { Level } from "../core/ir/version.js";
import { RunStop } from "../core/model/types.js";
import type { Obj } from "../core/util.js";
import { Waiting } from "../core/questions.js";
import { ChangeStopped } from "../core/backport/loop.js";

/** One connected client: something that takes messages. */
export interface Peer {
  send(message: Obj): void;
}

type Handler = (params: Obj, session: api.Session) => unknown | Promise<unknown>;

interface Method {
  run: Handler;
  /** Changes nothing and calls no model: answered at once, also while a gate or a generation runs. */
  reads?: boolean;
  /** What the stage events name as the artifact of the call. */
  artifact?: (params: Obj) => string | undefined;
}

class InvalidParams extends Error {}

const text = (params: Obj, name: string): string => {
  const value = params[name];
  if (typeof value !== "string" || value === "") throw new InvalidParams(`${name} is required and is a string`);
  return value;
};
const optional = (params: Obj, name: string): string | undefined => {
  const value = params[name];
  if (value !== undefined && typeof value !== "string") throw new InvalidParams(`${name} is a string`);
  return value as string | undefined;
};
const oneOf = <T extends string>(params: Obj, name: string, values: readonly T[]): T => {
  const value = text(params, name);
  if (!values.includes(value as T)) throw new InvalidParams(`${name} is one of ${values.join(", ")}`);
  return value as T;
};
/** G3 runs on an IR and a target: `artifact` may carry both as `<ir>@<target>`, or the target comes beside it. */
const artifactOf = (params: Obj): string => {
  const artifact = text(params, "artifact");
  const target = optional(params, "target");
  return target && !artifact.includes("@") ? `${artifact}@${target}` : artifact;
};

/** A person's answer is signed with their key; a name given as "by" proves nothing, and is refused (0052). */
function noBy(p: Obj): undefined {
  if (p["by"] !== undefined) throw new InvalidParams('"by" is no longer taken: an answer is signed with the key of the person (give "key", or set it in the settings)');
  return undefined;
}

/**
 * The use cases of the engine by name. Each is the one a CLI command runs; nothing is here that the CLI
 * cannot do, and nothing the CLI does is missing.
 */
export const METHODS: Record<string, Method> = {
  status: { reads: true, run: (_p, s) => api.status(s.root) },
  metrics: { reads: true, run: (p, s) => api.metrics(s.root, optional(p, "run")) },
  "interview.run": {
    artifact: (p) => optional(p, "brief"),
    run: (p, s) => {
      const fixture = optional(p, "fixture");
      const input: api.InterviewInput = fixture ? api.interviewFixture(fixture) : { ...(optional(p, "request") ? { request: optional(p, "request")! } : {}), ...(Array.isArray(p["answers"]) ? { answers: p["answers"] as string[] } : {}) };
      return api.interviewRun(s, text(p, "brief"), input);
    },
  },
  "policy.show": { run: (p, s) => api.policyShow(s.root, text(p, "ir"), optional(p, "version")) },
  "policy.showG3": { reads: true, run: (p, s) => api.policyShowG3(s.root, text(p, "ir"), optional(p, "target")) },
  "scenario.propose": { artifact: (p) => optional(p, "ir"), run: (p, s) => api.scenarioPropose(s, text(p, "ir"), optional(p, "intent")) },
  "change.open": {
    artifact: (p) => optional(p, "target"),
    run: (p, s) => {
      const diff = optional(p, "diff");
      const diffFile = optional(p, "diffFile");
      if (!diff && !diffFile) throw new InvalidParams("a change is opened with diff (its text) or diffFile");
      return api.changeOpen(s.root, { target: text(p, "target"), ...(diff ? { diff } : { diffFile: diffFile! }), ...(optional(p, "intent") ? { given: optional(p, "intent")! } : {}), ...(p["blind"] === true ? { blind: true } : {}), ...(optional(p, "ir") ? { ir: optional(p, "ir")! } : {}) });
    },
  },
  "change.read": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeRead(s, text(p, "id")) },
  "change.answer": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeAnswer(s.root, text(p, "id"), text(p, "question"), text(p, "answer")) },
  "change.intent": { artifact: (p) => optional(p, "id"), run: (p, s) => noBy(p) ?? api.changeIntent(s.root, text(p, "id"), text(p, "text"), { ...(p["neutral"] === true ? { neutral: true } : {}), ...(optional(p, "key") ? { key: optional(p, "key")! } : {}) }) },
  "change.scenarios": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeScenarios(s, text(p, "id")) },
  "change.packet": { reads: true, run: (p, s) => api.changeBehaviorPacket(s.root, text(p, "id")) },
  "change.behavior": { artifact: (p) => optional(p, "id"), run: (p, s) => noBy(p) ?? api.changeBehavior(s.root, text(p, "id"), text(p, "packet"), optional(p, "key")) },
  "change.revise": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeRevise(s, text(p, "id")) },
  "change.check": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeCheck(s, text(p, "id")) },
  "change.resolve": { artifact: (p) => optional(p, "id"), run: (p, s) => api.changeResolve(s.root, text(p, "id"), text(p, "question"), oneOf(p, "answer", ["code", "intent", "platform"] as const)) },
  "change.decide": { artifact: (p) => optional(p, "id"), run: (p, s) => noBy(p) ?? api.changeDecide(s.root, text(p, "id"), oneOf(p, "choice", ["freeze", "close", "park"] as const), optional(p, "key")) },
  "change.show": { reads: true, run: (p, s) => api.changeShow(s.root, optional(p, "id")) },
  "e1.table": { run: (_p, s) => api.e1Table(s.root) },
  "expect.transcribe": { artifact: (p) => optional(p, "ir"), run: (p, s) => api.expectTranscribe(s, text(p, "ir"), text(p, "text")) },
  "expect.check": {
    reads: true,
    run: (p, s) => {
      if (!Array.isArray(p["scenarios"])) throw new InvalidParams("scenarios is required and is a list");
      return api.expectCheck(s.root, text(p, "ir"), p["scenarios"] as Obj[]);
    },
  },
  "inbox.list": { reads: true, run: (_p, s) => api.inboxList(s.root) },
  "inbox.notify": { run: (_p, s) => api.inboxNotify(s.root) },
  "inbox.reopen": { run: (p, s) => api.inboxReopen(s.root, text(p, "subject"), text(p, "question"), optional(p, "key")) },
  "question.close": {
    run: (p, s) => {
      noBy(p);
      return api.questionClose(s.root, text(p, "brief"), text(p, "question"), { ...(optional(p, "answer") ? { answer: optional(p, "answer")! } : {}), ...(optional(p, "convention") ? { convention: optional(p, "convention")! } : {}), ...(optional(p, "key") ? { key: optional(p, "key")! } : {}) });
    },
  },
  "decision.add": {
    run: (p, s) =>
      noBy(p) ??
      api.decisionAdd(s.root, text(p, "log"), text(p, "decision"), {
        ...(optional(p, "supersedes") ? { supersedes: optional(p, "supersedes")! } : {}),
        ...(Array.isArray(p["rejected"]) ? { rejected: p["rejected"] as string[] } : {}),
        ...(optional(p, "side") ? { side: optional(p, "side") as "spec" | "code" } : {}),
        ...(Array.isArray(p["touches"]) ? { touches: p["touches"] as string[] } : {}),
        ...(optional(p, "change") ? { change: optional(p, "change")! } : {}),
        ...(optional(p, "key") ? { key: optional(p, "key")! } : {}),
      }),
  },
  "ir.write": { artifact: (p) => optional(p, "brief"), run: (p, s) => api.irWrite(s, text(p, "brief")) },
  "ir.check": { reads: true, run: (_p, s) => api.irCheck(s.root) },
  "ir.link": { run: (_p, s) => api.irLink(s.root) },
  "ir.view": { run: (_p, s) => api.irView(s.root) },
  "ir.graph": { reads: true, run: (p, s) => api.irGraph(s.root, optional(p, "id")) },
  "ir.vectors": { reads: true, run: (p, s) => api.irVectors(s.root, text(p, "id")) },
  "ir.views": { reads: true, run: (p, s) => api.viewVectorsOf(s.root, text(p, "id")) },
  "ir.freeze": { artifact: (p) => optional(p, "id"), run: (p, s) => api.irFreeze(s, text(p, "id")) },
  "ir.revise": { artifact: (p) => optional(p, "id"), run: (p, s) => api.irRevise(s, text(p, "id")) },
  "ir.replay": { reads: true, run: (p, s) => api.irReplay(s.root, optional(p, "id")) },
  "ir.bump": { artifact: (p) => optional(p, "id"), run: (p, s) => api.irBump(s.root, text(p, "id"), oneOf<Level>(p, "level", ["patch", "minor", "major"])) },
  "gate.run": { artifact: artifactOf, run: (p, s) => api.gateRun(s, text(p, "gate"), artifactOf(p)) },
  "gate.approve": {
    artifact: artifactOf,
    run: async (p, s) => {
      const { result, approval } = await api.gateApprove(s, text(p, "gate"), artifactOf(p), text(p, "packet"), optional(p, "key"));
      return { result, approval: approval?.id ?? null };
    },
  },
  "gate.packet": { artifact: artifactOf, run: (p, s) => api.gatePacket(s, text(p, "gate"), artifactOf(p)) },
  "approvers.list": { reads: true, run: (_p, s) => api.approversList(s.root) },
  "approvers.simulate": { run: (_p, s) => api.approversSimulate(s.root) },
  "approvers.sign": { run: (p, s) => api.approversSign(s.root, text(p, "people"), optional(p, "key")) },
  "approvers.trust": { run: (_p, s) => api.approversTrust(s.root) },
  "approvals.ratify": { run: (p, s) => api.approvalsRatify(s.root, optional(p, "key")) },
  "finding.list": { reads: true, run: (p, s) => api.findingList(s.root, text(p, "gate"), artifactOf(p)) },
  "finding.answer": { artifact: artifactOf, run: (p, s) => api.findingAnswer(s.root, text(p, "gate"), artifactOf(p), text(p, "id"), oneOf(p, "action", ["accept", "reject"] as const), optional(p, "evidence")) },
  "finding.decide": { artifact: artifactOf, run: (p, s) => noBy(p) ?? api.findingDecide(s.root, text(p, "gate"), artifactOf(p), text(p, "id"), oneOf(p, "action", ["uphold", "dismiss"] as const), text(p, "reason"), optional(p, "key")) },
  "pack.install": { run: (p, s) => api.packInstall(s.root, text(p, "target"), p["force"] === true) },
  "generate.plan": { reads: true, run: (p, s) => api.generatePlan(s.root, text(p, "target")) },
  "generate.run": { artifact: (p) => `${optional(p, "ir") ?? "*"}@${optional(p, "target") ?? ""}`, run: (p, s) => ((p as Record<string, unknown> | undefined)?.["cold"] === true ? api.generateCold(s, text(p, "target"), optional(p, "ir")) : api.generateRun(s, text(p, "target"), optional(p, "ir"))) },
  "generate.coldProof": {
    artifact: (p) => `*@${optional(p, "target") ?? ""}`,
    run: (p, s) => {
      const k = p["k"];
      if (k !== undefined && !(typeof k === "number" && Number.isInteger(k) && k > 0)) throw new InvalidParams("k is a whole number above zero");
      return api.coldProof(s, text(p, "target"), { ...(k !== undefined ? { k: k as number } : {}), ...(Array.isArray(p["units"]) ? { units: p["units"] as string[] } : {}) });
    },
  },
  "hand.adopt": {
    artifact: (p) => optional(p, "path"),
    run: (p, s) => api.handAdopt(s, text(p, "target"), text(p, "path"), { rung: oneOf(p, "rung", ["seed", "unit"] as const), ...(optional(p, "reason") ? { reason: optional(p, "reason")! } : {}), ...(optional(p, "owner") ? { owner: optional(p, "owner")! } : {}), ...(optional(p, "key") ? { key: optional(p, "key")! } : {}) }),
  },
  "hand.declare": { artifact: (p) => optional(p, "path"), run: (p, s) => api.handDeclare(s.root, text(p, "target"), text(p, "path"), optional(p, "note")) },
  "hand.decide": { artifact: (p) => optional(p, "path"), run: (p, s) => api.handDecide(s, text(p, "target"), text(p, "path"), oneOf(p, "choice", ["keep", "accept", "adapt"] as const), optional(p, "key")) },
  "hand.cap": { artifact: (p) => optional(p, "ir"), run: (p, s) => api.handCap(s.root, text(p, "target"), text(p, "ir"), optional(p, "key")) },
  "hand.list": { reads: true, run: (_p, s) => api.handStatus(s.root) },
  "hand.notify": { run: (_p, s) => api.handNotifyRun(s.root) },
  "tools.gradle": { run: (p, s) => api.toolsGradle(s.root, optional(p, "version")) },
  "replay.run": { reads: true, run: (_p, s) => api.replayRun(s.root) },
  "vectors.write": { artifact: (p) => optional(p, "id"), run: (p, s) => api.oracleWrite(s.root, text(p, "id"), "vectors") },
  "walks.write": { artifact: (p) => optional(p, "id"), run: (p, s) => api.oracleWrite(s.root, text(p, "id"), "walks") },
  "lock.migrate": { run: (p, s) => api.lockMigrate(s.root, optional(p, "target")) },
  "generate.reuse": { run: (p, s) => api.generateReuse(s.root, text(p, "from")) },
  "drift.check": { reads: true, run: (p, s) => api.driftCheck(s.root, optional(p, "target")) },
  "drift.restore": { run: (p, s) => api.driftRestore(s.root, optional(p, "target")) },
  "hook.install": { run: (_p, s) => api.hookInstall(s.root) },
  "eval.check": { reads: true, run: (_p, s) => api.evalCheck(s.root) },
  "eval.blocked": { reads: true, run: (_p, s) => api.evalBlocked(s.root) },
  "eval.canary": { run: (p, s) => api.evalCanary(s, { keep: p["keep"] === true }) },
  "eval.run": {
    run: (p, s) => api.evalRun(s, { ...(Array.isArray(p["cases"]) ? { cases: p["cases"] as string[] } : {}), keep: p["keep"] === true, ...(p["accept"] === true ? { accept: optional(p, "key") ?? "" } : {}) }),
  },
};

const ERRORS = { parse: -32700, request: -32600, method: -32601, params: -32602, engine: -32000 } as const;

/**
 * The engine over JSON-RPC 2.0. One instance serves one project root to any number of clients.
 * Calls that change the project run one at a time, in the order they came; calls that only read are answered at once.
 * Every client gets every event as a notification of the method `event`:
 *
 *   stage     a call started, finished or failed: {method, artifact?, phase, status?}
 *   finding   a finding of a gate, or one a person answered: {gate, artifact, id, severity?, status}
 *   approval  a person approved at a gate: {gate, artifact, approval, by}
 *   log       an entry of the run log as it is written: a model call with its cost, a retry, a gate, a generation
 */
export class RpcServer {
  private readonly peers = new Set<Peer>();
  private queue: Promise<unknown> = Promise.resolve();

  constructor(
    private readonly root: string,
    /** Replaces parts of the session every call runs with. For tests. */
    private readonly base: Partial<api.Session> = {},
  ) {}

  attach(peer: Peer): void {
    this.peers.add(peer);
  }

  detach(peer: Peer): void {
    this.peers.delete(peer);
  }

  /** Waits until every call taken so far has been answered. */
  async idle(): Promise<void> {
    await this.queue.catch(() => undefined);
  }

  private emit(type: string, params: Obj): void {
    for (const peer of this.peers) peer.send({ jsonrpc: "2.0", method: "event", params: { type, ...params } });
  }

  private onLog(entry: Obj): void {
    this.emit("log", { entry });
    if (entry["event"] === "gate") {
      for (const f of (entry["findings"] ?? []) as Obj[]) this.emit("finding", { gate: entry["gate"], artifact: entry["artifact"], ...f });
    }
    if (entry["event"] === "approval") this.emit("approval", { gate: entry["gate"], artifact: entry["artifact"], approval: entry["approval"], by: entry["by"] });
  }

  private async call(name: string, method: Method, params: Obj): Promise<unknown> {
    const session: api.Session = { ...this.base, root: this.root, onEvent: (entry) => this.onLog(entry) };
    const artifact = method.artifact?.(params);
    const stage = { method: name, ...(artifact ? { artifact } : {}) };
    if (!method.reads) this.emit("stage", { ...stage, phase: "started" });
    try {
      const result = (await method.run(params, session)) as Obj | undefined;
      if (!method.reads) {
        const status = (result?.["status"] ?? (result?.["result"] as Obj | undefined)?.["status"] ?? (typeof result?.["ok"] === "boolean" ? (result["ok"] ? "pass" : "fail") : undefined)) as string | undefined;
        this.emit("stage", { ...stage, phase: "finished", ...(status ? { status } : {}) });
        // A finding a person answered or decided is told like one a gate found.
        if (name.startsWith("finding.") && result) this.emit("finding", { gate: params["gate"], artifact, id: result["id"], severity: result["severity"], status: result["status"] });
      }
      return result ?? null;
    } catch (error) {
      if (!method.reads) this.emit("stage", { ...stage, phase: "failed", message: (error as Error).message });
      throw error;
    }
  }

  private async one(request: unknown): Promise<Obj | undefined> {
    const invalid = (message: string): Obj => ({ jsonrpc: "2.0", id: null, error: { code: ERRORS.request, message } });
    if (request === null || typeof request !== "object" || Array.isArray(request)) return invalid("a request is an object");
    const r = request as Obj;
    const id = r["id"];
    const notification = !("id" in r);
    if (r["jsonrpc"] !== "2.0" || typeof r["method"] !== "string") return invalid('a request has "jsonrpc": "2.0" and a method');
    if (!notification && id !== null && typeof id !== "string" && typeof id !== "number") return invalid("an id is a string, a number or null");
    const answer = (body: Obj): Obj | undefined => (notification ? undefined : { jsonrpc: "2.0", id, ...body });
    if (r["method"] === "rpc.methods") return answer({ result: { methods: Object.keys(METHODS).sort(), events: ["stage", "finding", "approval", "log"] } });
    const method = METHODS[r["method"] as string];
    if (!method) return answer({ error: { code: ERRORS.method, message: `there is no method ${r["method"]}; rpc.methods lists them` } });
    const params = r["params"] ?? {};
    if (params === null || typeof params !== "object" || Array.isArray(params)) return answer({ error: { code: ERRORS.params, message: "params is an object of named values" } });
    const run = (): Promise<unknown> => this.call(r["method"] as string, method, params as Obj);
    try {
      // Calls that change the project wait for the one before; a failed call does not stop the next.
      const result = method.reads ? await run() : await (this.queue = this.queue.catch(() => undefined).then(run));
      return answer({ result });
    } catch (error) {
      if (error instanceof InvalidParams) return answer({ error: { code: ERRORS.params, message: error.message } });
      const stop = error instanceof RunStop ? { stop: error.code, paused: error.pause } : error instanceof Waiting ? { waiting: error.status, subject: error.subject, questions: error.questions.map((q) => q.id) } : error instanceof ChangeStopped ? { waiting: "needs-human" } : {};
      return answer({ error: { code: ERRORS.engine, message: (error as Error).message, data: stop } });
    }
  }

  /** Takes one message as it came off the wire and gives what goes back, if anything. */
  async handle(raw: string): Promise<Obj | Obj[] | undefined> {
    let message: unknown;
    try {
      message = JSON.parse(raw);
    } catch {
      return { jsonrpc: "2.0", id: null, error: { code: ERRORS.parse, message: "the message is not JSON" } };
    }
    if (Array.isArray(message)) {
      if (message.length === 0) return { jsonrpc: "2.0", id: null, error: { code: ERRORS.request, message: "a batch has at least one request" } };
      const answers = (await Promise.all(message.map((m) => this.one(m)))).filter((a): a is Obj => a !== undefined);
      return answers.length > 0 ? answers : undefined;
    }
    return this.one(message);
  }
}
