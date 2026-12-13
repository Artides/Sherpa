import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { request } from "node:http";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { describe, expect, it } from "vitest";
import { METHODS, RpcServer } from "../src/server/rpc.js";
import { serveStdio, serveWebSocket } from "../src/server/serve.js";
import { NOW, REPO, briefed, sampleCopy } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

const call = (id: number | string, method: string, params?: unknown) => JSON.stringify({ jsonrpc: "2.0", id, method, ...(params !== undefined ? { params } : {}) });

/** A server on a briefed copy of the sample, with a stand-in for the models, and everything it told its client. */
async function served() {
  const session = await briefed();
  const rpc = new RpcServer(session.root, { provider: session.provider, runId: "test", now: NOW });
  const events: any[] = [];
  rpc.attach({ send: (m) => events.push((m as any).params) });
  const ask = async (method: string, params?: unknown) => (await rpc.handle(call(1, method, params))) as any;
  return { rpc, events, ask, root: session.root };
}

describe("the JSON-RPC server", () => {
  it("has a method for every command of the CLI", () => {
    const usage = /const USAGE = `([\s\S]*?)`;/.exec(readFileSync(join(REPO, "src/cli/main.ts"), "utf8"))![1]!;
    const commands = usage
      .split("\n")
      .filter((line) => /^ {2}[a-z]/.test(line))
      .map((line) => line.trim().split(/\s{2,}/)[0]!);
    // How a command line is named as a method: its words, with the forms the CLI folds into one command spelled out.
    const methodsOf = (command: string): string[] => {
      // A step of two words is a method in camel case: result-packet is change.resultPacket.
      const words = command
        .split(" ")
        .filter((w) => /^[a-z0-9|-]+$/i.test(w) && !w.startsWith("-") && !/^G\d/.test(w))
        .map((w) => w.replace(/-([a-z])/g, (_, c: string) => c.toUpperCase()));
      if (words[0] === "serve") return [];
      if (words[0] === "status" || words[0] === "metrics") return [words[0]];
      if (words[0] === "workspace") return ["workspace.state"];
      if (words[0] === "interview") return ["interview.run"];
      if (words[0] === "generate") return command.includes("--proof") ? ["generate.coldProof"] : ["generate.run", "generate.plan", "generate.reuse"];
      if (words[0] === "replay") return ["replay.run"];
      if (words[0] === "policy" && command.includes("--gate G3")) return ["policy.showG3"];
      if (words[0] === "drift") return ["drift.check", "drift.restore"];
      if (words[0] === "eval") return command.includes("--check") ? ["eval.check"] : command.includes("--blocked") ? ["eval.blocked"] : command.includes("--canary") ? ["eval.canary"] : ["eval.run"];
      if (words[0] === "finding" && words[1] === "accept|reject") return ["finding.answer"];
      if (words[0] === "finding" && words[1] === "uphold|dismiss") return ["finding.decide"];
      // The two flows (0171): create, spec and code start one; a step of several names is each of them.
      if (words[0] === "flow" && ["create", "spec", "code"].includes(words[1]!)) return ["flow.start"];
      if (words[0] === "flow" && words[1]!.includes("|")) return words[1]!.split("|").map((step) => `flow.${step}`);
      // The deprecated `change <step>` is every alias at once: they are checked against their flow method below.
      if (words[0] === "change" && words.length === 1) return [];
      return [`${words[0]}.${words[1]}`];
    };
    expect(commands.length).toBeGreaterThan(25);
    const needed = new Set(commands.flatMap(methodsOf));
    expect([...needed].filter((m) => !(m in METHODS))).toEqual([]);
    // And nothing is served that the CLI cannot do, but the deprecated aliases of 1.0 (0171).
    expect(Object.keys(METHODS).filter((m) => !needed.has(m) && METHODS[m]!.cli !== null && !METHODS[m]!.deprecated)).toEqual([]);
    // Every alias is a flow method, with the same run; only change.start keeps the run of 1.0, whose intent is a given line.
    const aliases = Object.entries(METHODS).filter(([, m]) => m.deprecated && m.deprecated !== "tools.ensure");
    expect(aliases.map(([n]) => n).every((n) => n.startsWith("change."))).toBe(true);
    expect(Object.keys(METHODS).filter((m) => m.startsWith("change.") && !METHODS[m]!.deprecated)).toEqual([]);
    for (const [name, m] of aliases) {
      expect(m.deprecated, name).toBe(`flow.${name.slice("change.".length)}`);
      expect(METHODS[m.deprecated!], name).toBeDefined();
      if (name !== "change.start") expect(m.run, name).toBe(METHODS[m.deprecated!]!.run);
    }
    // Only the methods of the protocol itself have no command: a command has no connection to greet, cancel or describe.
    expect(Object.keys(METHODS).filter((m) => METHODS[m]!.cli === null).sort()).toEqual(["rpc.cancel", "rpc.describe", "rpc.hello", "rpc.methods"]);
  });

  it("answers a call with what the use case gives, and lists its methods and events", async () => {
    const { ask } = await served();
    const status = await ask("status");
    expect(status).toMatchObject({ jsonrpc: "2.0", id: 1 });
    expect(status.result.briefs[0]).toMatchObject({ id: "notes", valid: true });
    expect(status.result.irs.map((i: any) => i.id).sort()).toEqual(["notes.app", "notes.domain", "notes.feature", "notes.note-store"]);
    const listed = (await ask("rpc.methods")).result;
    expect(listed.methods).toEqual(Object.keys(METHODS).sort());
    expect(listed.events).toEqual(["stage", "progress", "finding", "approval", "waiting", "workspace", "inbox", "release", "log"]);
    expect((await ask("ir.check")).result).toMatchObject({ ok: true });
    // The reading calls the streams of M9, M12 and M14 added: the same answers as their commands.
    expect((await ask("hand.list")).result).toEqual({ records: [], counts: {} });
    expect((await ask("policy.showG3", { ir: "notes.feature" })).result).toEqual([]);
    expect((await ask("ir.views", { id: "notes.feature" })).result).toMatchObject({ ir: "notes.feature", scenarios: expect.any(Array) });
    expect((await ask("ir.views")).error).toMatchObject({ code: -32602 });
    expect(Object.keys((await ask("eval.blocked")).result)).toContain("verifier");
    // The briefed copy has no target to generate for: nothing to write, nothing drifted.
    expect((await ask("replay.run")).result).toMatchObject({ targets: [], drift: [] });
    expect((await ask("hand.adopt", { target: "ios", path: "x", rung: "top" })).error).toMatchObject({ code: -32602 });
    expect((await ask("generate.coldProof", { target: "ios", k: 0 })).error).toMatchObject({ code: -32602 });
  });

  it("refuses what is not JSON-RPC 2.0 with the error codes of the specification", async () => {
    const { rpc, ask } = await served();
    expect(await rpc.handle("{not json")).toMatchObject({ id: null, error: { code: -32700 } });
    expect(await rpc.handle(JSON.stringify({ id: 1, method: "status" }))).toMatchObject({ id: null, error: { code: -32600 } });
    expect(await rpc.handle("[]")).toMatchObject({ error: { code: -32600 } });
    expect(await rpc.handle("7")).toMatchObject({ error: { code: -32600 } });
    expect(await ask("nothing.here")).toMatchObject({ id: 1, error: { code: -32601 } });
    expect(await ask("ir.vectors", {})).toMatchObject({ error: { code: -32602, message: "id is required and is a string" } });
    expect(await ask("ir.bump", { id: "notes.domain", level: "huge" })).toMatchObject({ error: { code: -32602 } });
    expect(await ask("status", [1, 2])).toMatchObject({ error: { code: -32602 } });
    // What the engine refuses is an error of the engine, with its words.
    // A gate that does not exist is a parameter out of its values, told before anything runs.
    expect(await ask("gate.run", { gate: "G9", artifact: "notes.domain" })).toMatchObject({ error: { code: -32602, message: expect.stringMatching(/gate is one of G1, G2, G3, G4/), data: { exit: 2 } } });
    expect(await ask("status", { verbose: true })).toMatchObject({ error: { code: -32602, message: "status takes no parameter verbose; it takes none" } });
    expect(await ask("ir.vectors", { id: "nothing" })).toMatchObject({ error: { code: -32000 } });
  });

  it("answers nothing to a notification, and answers a batch as a batch", async () => {
    const { rpc } = await served();
    expect(await rpc.handle(JSON.stringify({ jsonrpc: "2.0", method: "status" }))).toBeUndefined();
    const batch = (await rpc.handle(`[${call("a", "ir.check")},${JSON.stringify({ jsonrpc: "2.0", method: "status" })},${call("b", "nothing")}]`)) as any[];
    expect(batch.map((a) => [a.id, a.error?.code ?? "ok"])).toEqual([["a", "ok"], ["b", -32601]]);
  });

  it("tells every client the stages, the run log, the findings and the approvals as they happen", async () => {
    const { rpc, events, ask } = await served();
    const second: any[] = [];
    rpc.attach({ send: (m) => second.push((m as any).params) });
    const gate = await ask("gate.run", { gate: "G2", artifact: "notes.domain" });
    expect(gate.result.status).toBe("needs-human");
    const types = events.map((e) => e.type);
    expect(types[0]).toBe("stage");
    expect(events[0]).toMatchObject({ method: "gate.run", artifact: "notes.domain", phase: "started" });
    const stages = events.filter((e) => e.type === "stage");
    expect(stages.at(-1)).toMatchObject({ method: "gate.run", artifact: "notes.domain", phase: "finished", status: "needs-human", exit: 3 });
    // A person must act: told as such, and the files the gate wrote are told with their versions.
    expect(events.find((e) => e.type === "waiting")).toMatchObject({ method: "gate.run", artifact: "notes.domain", reason: "needs-human" });
    expect(events.at(-1)).toMatchObject({ type: "workspace", by: stages[0].call });
    expect(events.at(-1).changed).toContainEqual({ path: ".sherpa/findings/G2-notes.domain.yaml", version: expect.stringMatching(/^sha256:/) });
    // Progress, from the run log: the model calls so far and their cost.
    const progress = events.filter((e) => e.type === "progress");
    expect(progress.length).toBeGreaterThan(3);
    expect(progress.at(-1)).toMatchObject({ call: stages[0].call, method: "gate.run", calls: expect.any(Number), costUsd: expect.any(Number) });
    const log = events.filter((e) => e.type === "log").map((e) => e.entry);
    expect(log.filter((e) => e.event === "call").length).toBeGreaterThan(3);
    expect(log.every((e) => e.run === "test" && typeof e.at === "string")).toBe(true);
    expect(log.filter((e) => e.event === "call").every((e) => typeof e.costUsd === "number" && e.gate === "G2")).toBe(true);
    expect(log.at(-1)).toMatchObject({ event: "gate", gate: "G2", artifact: "notes.domain", status: "needs-human" });
    expect(second).toEqual(events);

    events.length = 0;
    const shown = await ask("gate.packet", { gate: "G2", artifact: "notes.domain" });
    events.length = 0;
    const approved = await ask("gate.approve", { gate: "G2", artifact: "notes.domain", packet: shown.result.packetHash, key: OWNER });
    expect(approved.result.approval).toMatch(/^G2-notes.domain-/);
    expect(events.find((e) => e.type === "approval")).toMatchObject({ gate: "G2", artifact: "notes.domain", approval: approved.result.approval, by: "sample-developer" });
    expect(events.filter((e) => e.type === "stage").at(-1)).toMatchObject({ phase: "finished", status: "pass", exit: 0 });

    // A call that only reads starts no stage.
    events.length = 0;
    await ask("status");
    expect(events).toEqual([]);
  });

  it("tells a finding when a gate finds it and when a person answers it, and a failed call as a failed stage", async () => {
    const session = await briefed((c) => (c.label === "g2.rule:notes.domain:TR-1" ? { label: c.label, output: { subjects: [{ verdict: "breaks", element: "Note", quote: "id: Note", reason: "seeded for the test" }] } } : undefined));
    const rpc = new RpcServer(session.root, { provider: session.provider, runId: "test", now: NOW });
    const events: any[] = [];
    rpc.attach({ send: (m) => events.push((m as any).params) });
    const ask = async (method: string, params?: unknown) => (await rpc.handle(call(1, method, params))) as any;
    const gate = await ask("gate.run", { gate: "G2", artifact: "notes.domain" });
    expect(gate.result.status).toBe("fail");
    const found = events.filter((e) => e.type === "finding");
    expect(found).toEqual([{ type: "finding", gate: "G2", artifact: "notes.domain", id: "g2.rule:TR-1:Note", severity: "blocking", status: "open" }]);
    events.length = 0;
    const answered = await ask("finding.answer", { gate: "G2", artifact: "notes.domain", id: "g2.rule:TR-1:Note", action: "accept" });
    expect(answered.result.status).toBe("accepted");
    expect(events.filter((e) => e.type !== "workspace").map((e) => [e.type, e.phase ?? e.status])).toEqual([["stage", "started"], ["stage", "finished"], ["finding", "accepted"]]);
    events.length = 0;
    expect(await ask("ir.freeze", { id: "nothing" })).toMatchObject({ error: { code: -32000 } });
    expect(events.filter((e) => e.type !== "workspace").map((e) => [e.type, e.phase])).toEqual([["stage", "started"], ["stage", "failed"]]);
  });

  it("runs the calls that change the project one at a time and in order, and answers a reading call meanwhile", async () => {
    const { rpc, events } = await served();
    const order: string[] = [];
    const first = rpc.handle(call("first", "gate.run", { gate: "G2", artifact: "notes.domain" })).then(() => order.push("first"));
    const second = rpc.handle(call("second", "gate.run", { gate: "G2", artifact: "notes.note-store" })).then(() => order.push("second"));
    const read = rpc.handle(call("read", "status")).then(() => order.push("read"));
    await Promise.all([first, second, read]);
    expect(order).toEqual(["read", "first", "second"]);
    const stages = events.filter((e) => e.type === "stage").map((e) => `${e.artifact} ${e.phase}`);
    expect(stages).toEqual(["notes.domain started", "notes.domain finished", "notes.note-store started", "notes.note-store finished"]);
    await rpc.idle();
  });
});

describe("the transports", () => {
  it("stdio: one message per line each way, events on the same stream, until the input ends", async () => {
    const root = sampleCopy();
    const [input, output] = [new PassThrough(), new PassThrough()];
    const lines: any[] = [];
    let rest = "";
    output.on("data", (chunk: Buffer) => {
      const parts = (rest + chunk.toString("utf8")).split("\n");
      rest = parts.pop()!;
      lines.push(...parts.filter((p) => p !== "").map((p) => JSON.parse(p)));
    });
    const done = serveStdio(new RpcServer(root), input, output);
    input.write(`${call(0, "rpc.hello", { protocol: "1.0" })}\n${call(1, "ir.check")}\n\n${call(2, "ir.link")}\n`);
    input.end(`${call(3, "nothing")}\n`);
    await done;
    expect(lines.filter((l) => l.id !== undefined).map((l) => [l.id, l.error?.code ?? "ok"]).sort()).toEqual([[0, "ok"], [1, "ok"], [2, "ok"], [3, -32601]]);
    expect(lines.filter((l) => l.method === "event").map((l) => [l.params.method, l.params.phase])).toEqual([["ir.link", "started"], ["ir.link", "finished"]]);
  });

  it("WebSocket: serves a client that gives the token, and tells it the events", async () => {
    const root = sampleCopy();
    const served = await serveWebSocket(new RpcServer(root), { port: 0 });
    try {
      expect(served.url).toMatch(/^ws:\/\/127\.0\.0\.1:\d+\/\?token=[0-9a-f]{32}$/);
      const socket = new WebSocket(served.url);
      const got: any[] = [];
      await new Promise<void>((resolve, reject) => {
        socket.onopen = () => resolve();
        socket.onerror = () => reject(new Error("the socket did not open"));
      });
      const until = (count: number) =>
        new Promise<void>((resolve) => {
          socket.onmessage = (event) => {
            got.push(JSON.parse(String(event.data)));
            if (got.length >= count) resolve();
          };
        });
      const hello = until(1);
      socket.send(call(0, "rpc.hello", { protocol: "1.0", events: ["stage"] }));
      await hello;
      expect(got[0].result).toMatchObject({ protocol: "1.1.0", capabilities: { signing: "local" } });
      const three = until(4);
      socket.send(call(1, "ir.link"));
      await three;
      expect(got.slice(1).map((m) => m.method ?? m.id)).toEqual(["event", "event", 1]);
      // To the connection that made the call, its stages name its request.
      expect(got[1].params).toMatchObject({ type: "stage", method: "ir.link", phase: "started", request: 1, call: expect.stringMatching(/^c\d+$/) });
      expect(got[3].result).toHaveProperty("changed");
      // A message larger than one small frame goes through whole: the graphs of the sample are tens of kilobytes.
      const big = until(5);
      socket.send(call(2, "ir.graph"));
      await big;
      expect(got[4].id).toBe(2);
      expect(JSON.stringify(got[4]).length).toBeGreaterThan(2000);
      expect(got[4].result.graphs.length).toBeGreaterThan(3);
      socket.close();
    } finally {
      await served.close();
    }
  });

  it("WebSocket: refuses a client without the token, and a page of another site even with it", async () => {
    const root = sampleCopy();
    const served = await serveWebSocket(new RpcServer(root), { port: 0, token: "the-token" });
    const upgrade = (path: string, headers: Record<string, string> = {}) =>
      new Promise<number>((resolve, reject) => {
        const r = request({ host: "127.0.0.1", port: served.port, path, headers: { Connection: "Upgrade", Upgrade: "websocket", "Sec-WebSocket-Version": "13", "Sec-WebSocket-Key": "dGhlIHNhbXBsZSBub25jZQ==", ...headers } });
        r.on("upgrade", (response, socket) => {
          socket.destroy();
          resolve(response.statusCode!);
        });
        r.on("response", (response) => {
          response.resume();
          resolve(response.statusCode!);
        });
        r.on("error", reject);
        r.end();
      });
    try {
      expect(await upgrade("/")).toBe(401);
      expect(await upgrade("/?token=wrong-one")).toBe(401);
      expect(await upgrade("/?token=the-token", { Origin: "https://example.com" })).toBe(403);
      expect(await upgrade("/?token=the-token", { Origin: "http://localhost:5173" })).toBe(101);
      expect(await upgrade("/?token=the-token")).toBe(101);
      // A client that is not a browser gives it in a header, out of the URL.
      expect(await upgrade("/", { Authorization: "Bearer the-token" })).toBe(101);
      expect(await upgrade("/", { Authorization: "Bearer wrong-one" })).toBe(401);
    } finally {
      await served.close();
    }
  });

  it("sherpa serve speaks the protocol on standard input and output", async () => {
    const root = sampleCopy();
    const child = spawn(process.execPath, [join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "src", "cli", "main.ts"), "serve", "--root", root], { stdio: ["pipe", "pipe", "inherit"] });
    let out = "";
    child.stdout.on("data", (chunk: Buffer) => (out += chunk.toString("utf8")));
    child.stdin.end(`${call(0, "rpc.hello", { protocol: "1.0" })}\n${call(1, "rpc.methods")}\n${call(2, "ir.check")}\n`);
    const code = await new Promise<number | null>((resolve) => child.on("close", resolve));
    expect(code).toBe(0);
    const answers = out.trim().split("\n").map((l) => JSON.parse(l)).filter((a) => a.id !== undefined);
    expect(answers.map((a) => a.id).sort()).toEqual([0, 1, 2]);
    expect(answers.find((a) => a.id === 0).result.engine).toEqual({ name: "sherpa", version: expect.any(String) });
    expect(answers.find((a) => a.id === 2).result.ok).toBe(true);
  }, 60000);
});
