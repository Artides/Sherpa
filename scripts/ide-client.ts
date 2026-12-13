// A client of `sherpa serve` with no CLI: what an IDE does, in the fewest lines (M15, docs/protocol.md). It speaks JSON-RPC over
// the server's standard input and output, or over a WebSocket, and keeps the events it is told.
//
//   npx tsx scripts/ide-client.ts --root examples/notes                 the handshake and the workspace's state; no model is called
//   npx tsx scripts/ide-client.ts --root <copy> --change <diff> --target ios --key <key.pub>
//                                                                        a change from the hand edit to G4; this calls models
//
// `test/ide-client.test.ts` runs `changeSequence` on a copy of the sample, with stand-ins for the models and the tools.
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
    return this.call("rpc.hello", { protocol: "1.0", client: { name: "ide-client", version: "1.0.0" } });
  }
}

export interface ChangeOptions {
  target: string;
  /** The diff of the hand edit, as text. */
  diff: string;
  key: string;
  /** How the client answers a question of the diff reader. */
  answer?: (question: Json) => string;
  /** Every target G3 is approved on, after the change's IR is frozen; the change's own target when absent. */
  targets?: string[];
  composition?: string;
}

/**
 * The sequence of a change through the server, as an IDE drives it: open the change, read it, answer, intent (signed),
 * scenarios, the Behavior packet signed, revise, the checks, G2 approved and the freeze, generate, G3 approved per target, G4.
 * Every step is a method; every approval is of a packet the client was shown.
 */
export async function changeSequence(client: IdeClient, options: ChangeOptions): Promise<Json> {
  const steps: Json[] = [];
  const step = async (method: string, params: Json) => {
    const result = await client.call(method, params);
    steps.push({ method, result });
    return result;
  };
  const change = await step("change.open", { target: options.target, diff: options.diff });
  const id = change.id as string;
  const read = await step("change.read", { id });
  for (const q of read.kept) await step("change.answer", { id, question: q.id, answer: options.answer?.(q) ?? q.default });
  await step("change.intent", { id, text: "Once the user changes the title after a failed save, the notice of the failure goes away.", key: options.key });
  await step("change.scenarios", { id });
  const packet = await step("change.packet", { id });
  await step("change.behavior", { id, packet: packet.hash, key: options.key });
  await step("change.revise", { id });
  const checked = await step("change.check", { id });
  const ir = checked.ir as string;
  const approve = async (gate: string, artifact: string, target?: string) => {
    const shown = await step("gate.packet", { gate, artifact, ...(target ? { target } : {}) });
    return shown.packetHash ? step("gate.approve", { gate, artifact, ...(target ? { target } : {}), packet: shown.packetHash, key: options.key }) : shown;
  };
  await approve("G2", ir);
  const frozen = await step("ir.freeze", { id: ir });
  const results: Json = { change: id, status: checked.status, frozen: frozen.frozen };
  for (const target of options.targets ?? [options.target]) {
    results[`generate@${target}`] = (await step("generate.run", { target })).ok;
    results[`G3@${target}`] = (await approve("G3", ir, target)).result?.status;
  }
  if (options.composition) results["G4"] = (await step("gate.run", { gate: "G4", artifact: options.composition })).status;
  return { ...results, steps };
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
    const done = await changeSequence(client, { target: flag("target") ?? "ios", diff: readFileSync(diff, "utf8"), key: flag("key") ?? "" });
    console.log(JSON.stringify({ ...done, steps: done["steps"].map((s: Json) => s["method"]) }, null, 2));
  }
  child.stdin.end();
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) void main();
