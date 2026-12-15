// A client of `sherpa serve` with no CLI: what an IDE does, in the fewest lines (M15, docs/protocol.md). It speaks JSON-RPC over
// the server's standard input and output, or over a WebSocket, and keeps the events it is told.
//
//   npx tsx scripts/ide-client.ts --root examples/notes                 the handshake and the workspace's state; no model is called
//   npx tsx scripts/ide-client.ts --root <copy> --change <diff> --target ios --key <key.pub>
//                                                                        a change from the hand edit to G4; this calls models
//
// `test/ide-client.test.ts` runs `flowSequence` on a copy of the sample, with stand-ins for the models and the tools.
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { join, resolve } from "node:path";
import type { Readable, Writable } from "node:stream";

type Json = Record<string, any>;

export class RpcError extends Error {
  constructor(
    readonly code: number,
    message: string,
    readonly data: Json = {},
  ) {
    super(message);
  }
}

export class IdeClient {
  private next = 1;
  private readonly pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();
  readonly events: Json[] = [];
  private readonly listeners: ((event: Json) => void)[] = [];

  private constructor(private readonly write: (line: string) => void) {}

  /** Over a pair of streams: one message per line each way. */
  static overStreams(input: Readable, output: Writable): IdeClient {
    const client = new IdeClient((line) => output.write(`${line}\n`));
    createInterface({ input, crlfDelay: Infinity }).on("line", (line) => line.trim() && client.receive(JSON.parse(line)));
    return client;
  }

  /** Over a WebSocket, once it is open. */
  static overWebSocket(socket: WebSocket): IdeClient {
    const client = new IdeClient((line) => socket.send(line));
    socket.onmessage = (event) => client.receive(JSON.parse(String(event.data)));
    return client;
  }

  private receive(message: Json): void {
    if (message["method"] === "event") {
      this.events.push(message["params"]);
      for (const listen of this.listeners) listen(message["params"]);
      return;
    }
    const waiting = this.pending.get(message["id"]);
    if (!waiting) return;
    this.pending.delete(message["id"]);
    if (message["error"]) waiting.reject(new RpcError(message["error"].code, message["error"].message, message["error"].data));
    else waiting.resolve(message["result"]);
  }

  /** Sends a request; gives its ID at once (for rpc.cancel) and its answer later. */
  send<T = any>(method: string, params: Json = {}): { id: number; answer: Promise<T> } {
    const id = this.next++;
    const answer = new Promise<T>((resolve, reject) => this.pending.set(id, { resolve, reject }));
    this.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return { id, answer };
  }

  call<T = any>(method: string, params: Json = {}): Promise<T> {
    return this.send<T>(method, params).answer;
  }

  on(listen: (event: Json) => void): void {
    this.listeners.push(listen);
  }

  hello(): Promise<Json> {
    return this.call("rpc.hello", { protocol: "1.1", client: { name: "ide-client", version: "1.1.0" } });
  }
}

export interface FlowOptions {
  /** How the flow starts: `flow.start`'s parameters (flow B: `{mode: "code", target, diff}`). */
  start: Json;
  key: string;
  /** How the client answers a question the flow asks (the interviewer, the diff reader); its default when absent. */
  answer?: (question: Json) => string;
  /** The person's intent, when the flow asks for it. */
  intent?: string;
}

/**
 * A flow through the server, as an IDE drives it (0171, docs/ide-guide.md): `flow.start`, then a loop on `flow.status`. While
 * nobody must act, `flow.next` runs the one next machine step; when someone must, `waiting` says who and what, and the client
 * acts: `flow.answer` for each question, `flow.intent`, `flow.confirm` (the brief, the scenarios), `finding.decide` for a judge's
 * question (S2-02) or `flow.greenLight` over the packet the status showed (0183). No step is hard-coded: the order is the engine's.
 */
export async function flowSequence(client: IdeClient, options: FlowOptions): Promise<Json> {
  const steps: Json[] = [];
  const phases: string[] = [];
  const step = async (method: string, params: Json) => {
    const result = await client.call(method, params);
    steps.push({ method, result });
    return result;
  };
  const started = await step("flow.start", options.start);
  const id = started.id as string;
  for (let i = 0; i < 100; i++) {
    const status = await client.call("flow.status", { id });
    if (phases.at(-1) !== status.phase) phases.push(status.phase);
    if (status.phase === "done") return { flow: id, phase: status.phase, status: status.change.status, phases, count: status.count, steps };
    const waiting = status.waiting;
    if (!waiting) {
      await step("flow.next", { id });
      continue;
    }
    if (waiting.what === "answer" && waiting.act === "flow.answer") for (const q of waiting.questions ?? []) await step("flow.answer", { id, question: q.id, answer: options.answer?.(q) ?? q.default ?? "default" });
    else if (waiting.what === "intent" && options.intent) await step("flow.intent", { id, text: options.intent, key: options.key });
    else if (waiting.what === "confirm") await step("flow.confirm", { id, packet: waiting.packet, key: options.key });
    else if (waiting.what === "green-light") await step("flow.greenLight", { id, packet: waiting.packet, key: options.key });
    // A question of the brief or the reviser: this client takes its default.
    else if (waiting.act === "question.close") for (const q of waiting.questions ?? []) await step("question.close", { brief: waiting.subject, question: q.id, key: options.key });
    // A judge's question (S2-02): this client keeps the IR as it is; an IDE shows the two answers and the one proposed.
    else if (waiting.act === "finding.decide") for (const q of waiting.questions ?? []) await step("finding.decide", { gate: q.gate, artifact: q.artifact, id: q.id, action: "dismiss", reason: "answered by the client: the IR says what it means", key: options.key });
    else return { flow: id, phase: status.phase, status: status.change.status, phases, waiting, steps };
  }
  throw new Error(`${id} did not end`);
}

async function main(): Promise<void> {
  const flag = (name: string) => {
    const at = process.argv.indexOf(`--${name}`);
    return at >= 0 ? process.argv[at + 1] : undefined;
  };
  const root = resolve(flag("root") ?? ".");
  const child = spawn(process.execPath, [join(import.meta.dirname, "..", "node_modules", "tsx", "dist", "cli.mjs"), join(import.meta.dirname, "..", "src", "cli", "main.ts"), "serve", "--root", root, "--watch", "0"], { stdio: ["pipe", "pipe", "inherit"] });
  const client = IdeClient.overStreams(child.stdout, child.stdin);
  client.on((e) => e["type"] === "stage" && console.error(`${e["method"]} ${e["phase"]}${e["exit"] !== undefined ? ` (exit ${e["exit"]})` : ""}`));
  const hello = await client.hello();
  console.log(`protocol ${hello.protocol}, ${hello.methods.length} methods, root ${hello.root}`);
  const state = await client.call("workspace.state");
  console.log(`${state.briefs.length} brief(s), ${state.irs.length} IR(s), ${state.approvals.length} approval(s), ${state.changes.length} change(s)`);
  const diff = flag("change");
  if (diff) {
    const { readFileSync } = await import("node:fs");
    const done = await flowSequence(client, { start: { mode: "code", target: flag("target") ?? "ios", diff: readFileSync(diff, "utf8") }, key: flag("key") ?? "", ...(flag("intent") ? { intent: flag("intent")! } : {}) });
    console.log(JSON.stringify({ ...done, steps: done["steps"].map((s: Json) => s["method"]) }, null, 2));
  }
  child.stdin.end();
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) void main();
