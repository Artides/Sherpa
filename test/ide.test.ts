import { mkdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { Workspace } from "../src/core/workspace.js";
import { replay } from "../src/core/ir/operations.js";
import { RpcServer, describe as describeTable } from "../src/server/rpc.js";
import { serveWebSocket } from "../src/server/serve.js";
import { NOW, briefed, freeze } from "./support/stand-in.js";
import { OWNER, STRANGER } from "./support/signers.js";

const call = (id: number | string, method: string, params?: unknown) => JSON.stringify({ jsonrpc: "2.0", id, method, ...(params !== undefined ? { params } : {}) });

/** A server on a briefed copy, and two clients connected as a transport connects them, each with what it was told. */
async function twoClients(options: { local?: boolean } = {}) {
  const session = await briefed();
  const rpc = new RpcServer(session.root, { provider: session.provider, runId: "test", now: NOW });
  const client = (local = true) => {
    const told: any[] = [];
    const connection = rpc.connect({ send: (m) => told.push(m) }, { local });
    const ask = async (id: number | string, method: string, params?: unknown) => (await connection.handle(call(id, method, params))) as any;
    const events = () => told.filter((m) => m.method === "event").map((m) => m.params);
    return { connection, told, ask, events };
  };
  const a = client(options.local ?? true);
  const b = client();
  return { rpc, root: session.root, session, a, b, client };
}

const hello = { protocol: "1.0" };

describe("the handshake and versions (0120)", () => {
  it("refuses every call of a connection before rpc.hello, and a version it does not speak", async () => {
    const { a } = await twoClients();
    expect(await a.ask(1, "status")).toMatchObject({ id: 1, error: { code: -32002, data: { exit: 2 } } });
    expect(await a.ask(2, "rpc.hello", { protocol: "2.0" })).toMatchObject({ error: { code: -32003, data: { server: "1.1.0", exit: 2 } } });
    // A minor version the server does not have yet is a client that expects what is not here.
    expect(await a.ask(3, "rpc.hello", { protocol: "1.9" })).toMatchObject({ error: { code: -32003 } });
    expect(await a.ask(4, "rpc.hello", { protocol: "one" })).toMatchObject({ error: { code: -32602 } });
    expect(await a.ask(5, "status")).toMatchObject({ error: { code: -32002 } });
    const greeted = await a.ask(6, "rpc.hello", { protocol: "1.0.0", client: { name: "test-ide", version: "0.1" } });
    expect(greeted.result).toMatchObject({ protocol: "1.1.0", engine: { name: "sherpa" }, capabilities: { cancel: true, progress: true, versions: true, signing: "ssh", acts: "local" } });
    expect(greeted.result.reserved).toEqual({ methods: {}, events: {}, params: { change: "a later minor version" } });
    expect(greeted.result.methods).toEqual(expect.arrayContaining(["target.show", "release.cut", "tools.ensure", "app.facts"]));
    expect(greeted.result.events).toContain("release");
    expect((await a.ask(7, "status")).result.briefs[0].id).toBe("notes");
  });

  it("an unknown parameter is refused, and so is the reserved change; a secret's value never comes over the wire", async () => {
    const { a } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    // M16: a secret is recorded by reference only; its value, or the command line's prompt, is refused before anything runs.
    expect(await a.ask(8, "target.secret", { target: "ios", field: "apiKey", value: "s3cret" })).toMatchObject({ error: { code: -32602, message: expect.stringMatching(/takes no parameter value/) } });
    expect(await a.ask(9, "target.secret", { target: "ios", field: "apiKey", prompt: true })).toMatchObject({ error: { code: -32602 } });
    expect(await a.ask(2, "ir.check", { change: "CH-1" })).toMatchObject({ error: { code: -32602, message: "change is reserved: it arrives with a later minor version" } });
    expect(await a.ask(3, "ir.read", { id: "notes.domain", colour: "red" })).toMatchObject({ error: { code: -32602, message: expect.stringMatching(/takes no parameter colour; it takes id, view/) } });
  });

  it("describes its methods as data: parameters, flags, exit codes", async () => {
    const { a } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    const table = (await a.ask(1, "rpc.describe")).result;
    expect(table).toEqual(JSON.parse(JSON.stringify(describeTable())));
    const approve = table.methods.find((m: any) => m.name === "gate.approve");
    expect(approve).toMatchObject({ signs: true, long: true, reads: false, exit: "0 pass, 1 fail, 3 needs a person" });
    expect(approve.params.map((p: any) => p.name)).toEqual(["gate", "artifact", "target", "packet", "key", "base"]);
  });
});

describe("authentication (0120)", () => {
  it("over WebSocket: no token, no connection; with it, still hello first", async () => {
    const { root } = await twoClients();
    const served = await serveWebSocket(new RpcServer(root), { port: 0, token: "the-token" });
    try {
      const refused = new WebSocket(`ws://127.0.0.1:${served.port}/`);
      await new Promise<void>((resolve) => {
        refused.onerror = () => resolve();
        refused.onopen = () => resolve();
      });
      expect(refused.readyState).not.toBe(WebSocket.OPEN);
      const socket = new WebSocket(served.url);
      await new Promise<void>((resolve) => (socket.onopen = () => resolve()));
      const answer = new Promise<any>((resolve) => (socket.onmessage = (e) => resolve(JSON.parse(String(e.data)))));
      socket.send(call(1, "status"));
      expect(await answer).toMatchObject({ id: 1, error: { code: -32002 } });
      socket.close();
    } finally {
      await served.close();
    }
  });
});

describe("cancellation and progress (0121)", () => {
  it("a cancelled run stops at its next model call and says so; a queued one never starts", async () => {
    const { a, session } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    const before = session.provider.calls.length;
    // The client cancels as soon as it is told the gate's first model call.
    let cancelled: Promise<any> | undefined;
    const send = a.connection.subscriber!.peer.send;
    a.connection.subscriber!.peer.send = (m: any) => {
      send(m);
      if (!cancelled && m.params?.type === "progress" && m.params.request === 1) cancelled = a.connection.handle(call(9, "rpc.cancel", { id: 1 }));
    };
    const running = a.ask(1, "gate.run", { gate: "G2", artifact: "notes.domain" });
    const queued = a.ask(2, "gate.run", { gate: "G2", artifact: "notes.note-store" });
    const second = await a.ask(3, "rpc.cancel", { id: 2 });
    expect(second.result).toMatchObject({ state: "queued" });
    const [first, other] = await Promise.all([running, queued]);
    expect(((await cancelled) as any).result).toMatchObject({ state: "running" });
    expect(first.error).toMatchObject({ code: -32800, data: { cancelled: true, exit: 4, started: true } });
    expect(other.error).toMatchObject({ code: -32800, data: { cancelled: true, started: false } });
    // One model call was made, the one the client was told of; none after the cancellation.
    expect(session.provider.calls.length - before).toBe(1);
    const stages = a.events().filter((e) => e.type === "stage");
    expect(stages.map((e) => [e.request, e.phase])).toEqual([[1, "started"], [1, "cancelled"], [2, "cancelled"]]);
    expect(stages[1].exit).toBe(4);
    const log = a.events().filter((e) => e.type === "log").map((e) => e.entry);
    expect(log.at(-1)).toMatchObject({ event: "paused", reason: "cancelled" });
    // The same call, run again, goes on: what was answered is in the cache.
    expect((await a.ask(4, "gate.run", { gate: "G2", artifact: "notes.domain" })).result.status).toBe("needs-human");
    expect(await a.ask(5, "rpc.cancel", { id: 4 })).toMatchObject({ error: { code: -32000 } });
  });
});

describe("reads during a write", () => {
  it("policy.show is a read: it answers while a write runs, not after it (S0-16)", async () => {
    const { a } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    const order: string[] = [];
    const write = a.ask(1, "gate.run", { gate: "G2", artifact: "notes.domain" }).then((r) => (order.push("write"), r));
    const read = a.ask(2, "policy.show", { ir: "notes.domain" }).then((r) => (order.push("read"), r));
    const [written, shown] = await Promise.all([write, read]);
    expect(written.result.status).toBe("needs-human");
    // A draft has no verdict yet: the answer is the engine's refusal, given at once.
    expect(shown.error.message).toMatch(/no verdict of the policy/);
    expect(order).toEqual(["read", "write"]);
  });
});

describe("two clients (0122)", () => {
  it("a second client's write on a version it did not see is refused with the live version, and both are told what changed", async () => {
    const { a, b } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    await b.ask(0, "rpc.hello", hello);
    const seen = (await a.ask(1, "ir.read", { id: "notes.domain" })).result;
    expect(seen).toMatchObject({ id: "notes.domain", status: "draft", path: ".sherpa/ir/notes.domain.yaml", fileVersion: expect.stringMatching(/^sha256:/), shown: "yaml" });
    expect(seen.text).toContain("id: NoteLifecycle");
    // B renames first, on the version it read.
    const renamed = await b.ask(1, "ir.rename", { id: "notes.domain", element: "InvalidNote", to: "RefusedNote", base: seen.fileVersion });
    expect(renamed.result).toMatchObject({ from: "InvalidNote", to: "RefusedNote" });
    const live = (await b.ask(2, "ir.read", { id: "notes.domain" })).result.fileVersion;
    expect(live).not.toBe(seen.fileVersion);
    // A acts on what it read before: refused, with the live version, and nothing written.
    const stale = await a.ask(2, "ir.rename", { id: "notes.domain", element: "NoteStatus", to: "NoteState", base: seen.fileVersion });
    expect(stale.error).toMatchObject({ code: -32001, data: { exit: 5, artifact: "notes.domain", base: seen.fileVersion, live } });
    expect((await a.ask(3, "ir.read", { id: "notes.domain" })).result.text).toContain("id: NoteStatus");
    // A was told of B's write, with the files and their versions.
    const told = a.events().find((e) => e.type === "workspace");
    expect(told.changed).toContainEqual({ path: ".sherpa/ir/notes.domain.yaml", version: live });
    // With the live version, A's write goes through.
    expect((await a.ask(4, "ir.rename", { id: "notes.domain", element: "NoteStatus", to: "NoteState", base: live })).result.to).toBe("NoteState");
  });

  it("a change made outside the server is told at the periodic check, by outside", async () => {
    const { rpc, a, root } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    rpc.tick(NOW());
    writeFileSync(join(root, ".sherpa/rules/spec.yaml"), `${readFileSync(join(root, ".sherpa/rules/spec.yaml"), "utf8")}\n`);
    rpc.tick(NOW());
    expect(a.events().filter((e) => e.type === "workspace")).toEqual([{ type: "workspace", by: "outside", changed: [{ path: ".sherpa/rules/spec.yaml", version: expect.stringMatching(/^sha256:/) }] }]);
  });
});

describe("signing over the server (0123)", () => {
  it("no key material crosses the wire: a key given as its bytes is refused, and a signed approval sends none back", async () => {
    const { a } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    const material = readFileSync(OWNER, "utf8");
    expect(material).toContain("PRIVATE KEY");
    const shown = (await a.ask(1, "gate.packet", { gate: "G2", artifact: "notes.domain" })).result;
    const given = await a.ask(2, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: shown.packetHash, key: material });
    expect(given.error).toMatchObject({ code: -32602, message: expect.stringMatching(/the key itself is never sent/) });
    expect(await a.ask(3, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: shown.packetHash, key: "ssh-ed25519 AAAAC3Nza" })).toMatchObject({ error: { code: -32602 } });
    // The safe flow: the key is named by its path on this machine, and the server signs with ssh-keygen.
    const approved = await a.ask(4, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: shown.packetHash, key: OWNER });
    expect(approved.result.approval).toMatch(/^G2-notes.domain-/);
    const wire = JSON.stringify(a.told) + JSON.stringify([given, approved]);
    expect(wire).not.toMatch(/PRIVATE KEY/);
    expect(wire).not.toContain(material.split("\n")[1]!);
  });

  it("an approval over the server without a valid signature is refused", async () => {
    const { a, root } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    const shown = (await a.ask(1, "gate.packet", { gate: "G2", artifact: "notes.domain" })).result;
    const stranger = await a.ask(2, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: shown.packetHash, key: STRANGER });
    expect(stranger.error).toMatchObject({ code: -32000, data: { exit: 1 } });
    expect(await a.ask(3, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: "sha256:0", key: OWNER })).toMatchObject({ error: { code: -32000 } });
    expect(Workspace.load(root).file("notes.domain")).toBeDefined();
    expect((await a.ask(4, "workspace.state")).result.approvals.filter((x: any) => x.gate === "G2")).toEqual([]);
  });

  it("a connection that is not on this machine cannot sign", async () => {
    const { a } = await twoClients({ local: false });
    expect((await a.ask(0, "rpc.hello", hello)).result.capabilities.acts).toBe("none");
    expect(await a.ask(1, "gate.approve", { gate: "G2", artifact: "notes.domain", packet: "sha256:0", key: OWNER })).toMatchObject({ error: { code: -32004, data: { exit: 5 } } });
    expect((await a.ask(2, "ir.check")).result.ok).toBe(true);
  });

  it("an answer that would carry a private key is not sent", async () => {
    const { a, root } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    writeFileSync(join(root, "notes.txt"), readFileSync(OWNER, "utf8"));
    expect(await a.ask(1, "file.read", { path: "notes.txt" })).toMatchObject({ error: { code: -32000, message: "the answer held a private key and was not sent" } });
  });
});

describe("what an IDE reads, and the rename (0124)", () => {
  it("reads the workspace, a file, an IR's view and where an element is named", async () => {
    const { a, root } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    await a.ask(1, "ir.view");
    const state = (await a.ask(2, "workspace.state")).result;
    expect(state.version).toMatch(/^sha256:/);
    expect(state.irs.map((i: any) => [i.id, i.path])).toContainEqual(["notes.domain", ".sherpa/ir/notes.domain.yaml"]);
    expect(state.approvals.map((x: any) => x.gate)).toEqual(["G1"]);
    expect(state.briefs[0]).toMatchObject({ id: "notes", fileVersion: expect.stringMatching(/^sha256:/) });
    expect(Object.keys(state)).toEqual(expect.arrayContaining(["gates", "findings", "changes", "inbox", "hand"]));
    const view = (await a.ask(3, "ir.read", { id: "notes.domain", view: "markdown" })).result;
    expect(view).toMatchObject({ shown: "markdown", view: ".sherpa/views/notes.domain.md" });
    expect(view.text).toMatch(/^<!-- Generated by sherpa/);
    const file = (await a.ask(4, "file.read", { path: ".sherpa/views/notes.domain.md" })).result;
    expect(file).toMatchObject({ encoding: "utf8", text: view.text, version: expect.stringMatching(/^sha256:/) });
    expect(await a.ask(5, "file.read", { path: "../outside" })).toMatchObject({ error: { code: -32000, message: expect.stringMatching(/not under the project's root/) } });
    mkdirSync(join(root, ".git"), { recursive: true });
    writeFileSync(join(root, ".git", "config"), "x");
    expect(await a.ask(6, "file.read", { path: ".git/config" })).toMatchObject({ error: { code: -32000 } });
    symlinkSync("/etc/hosts", join(root, "hosts"));
    expect(await a.ask(7, "file.read", { path: "hosts" })).toMatchObject({ error: { message: expect.stringMatching(/outside the project's root/) } });
    const refs = (await a.ask(8, "ir.refs", { id: "notes.domain", element: "NoteLifecycle" })).result;
    expect(refs.declaration).toMatchObject({ file: ".sherpa/ir/notes.domain.yaml", kind: "declaration", path: ["stateMachines", 0, "id"] });
    const kinds = refs.references.map((r: any) => `${r.ir} ${r.kind}`);
    expect(kinds).toEqual(expect.arrayContaining(["notes.domain reference", "notes.domain prose", "notes.feature dependent"]));
    expect(refs.references.filter((r: any) => r.ir === "notes.feature" && r.kind === "dependent").map((r: any) => r.path[0])).toEqual(expect.arrayContaining(["requires", "useCases"]));
  });

  it("renames an element and its references by recorded operations; a frozen file, a collision or a frozen dependent is refused", async () => {
    const { a, root } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    expect(await a.ask(1, "ir.rename", { id: "notes.domain", element: "NoteLifecycle", to: "Note" })).toMatchObject({ error: { code: -32000, data: { rule: "rename/collision", exit: 5 } } });
    expect(await a.ask(2, "ir.rename", { id: "notes.domain", element: "title", to: "heading" })).toMatchObject({ error: { data: { rule: "rename/not-element" } } });
    expect(await a.ask(3, "ir.rename", { id: "notes.domain", element: "NoteLifecycle", to: "note-life" })).toMatchObject({ error: { data: { rule: "rename/name" } } });
    const done = (await a.ask(4, "ir.rename", { id: "notes.domain", element: "NoteLifecycle", to: "NoteLife" })).result;
    expect(done.files.sort()).toEqual([".sherpa/ir/notes.domain.yaml", ".sherpa/ir/notes.feature.yaml"]);
    expect(done.prose.map((p: any) => p.ir)).toContain("notes.domain");
    const ws = Workspace.load(root);
    expect(ws.file("notes.feature")!.source.text).toContain("domain.NoteLife,");
    expect(ws.file("notes.feature")!.source.text).not.toMatch(/domain\.NoteLifecycle\b/);
    // Every byte came from a recorded operation: the replay gives the same files, and the checks pass as before.
    for (const file of [".sherpa/ir/notes.domain.yaml", ".sherpa/ir/notes.feature.yaml"]) expect(replay(root, file).ok).toBe(true);
    expect((await a.ask(5, "ir.check")).result.ok).toBe(true);
    expect((await a.ask(6, "ir.replay")).result.ok).toBe(true);
  });

  it("refuses a rename in a frozen file, and one a frozen dependent uses", async () => {
    const { a, session } = await twoClients();
    await freeze(session, "notes.domain");
    await a.ask(0, "rpc.hello", hello);
    expect(await a.ask(1, "ir.rename", { id: "notes.domain", element: "InvalidNote", to: "RefusedNote" })).toMatchObject({ error: { data: { rule: "rename/frozen" } } });
    await freeze(session, "notes.note-store", "notes.feature");
    expect((await a.ask(2, "ir.bump", { id: "notes.domain", level: "minor" })).error).toBeUndefined();
    expect(await a.ask(3, "ir.rename", { id: "notes.domain", element: "Note", to: "Memo" })).toMatchObject({ error: { data: { rule: "rename/frozen-dependent" } } });
    // What no frozen file uses is still part of what the domain provides: renaming it in a minor version breaks the version rule,
    // and the trial on a copy says so before anything is written.
    const before = readFileSync(join(session.root, ".sherpa/ir/notes.domain.yaml"), "utf8");
    expect(await a.ask(4, "ir.rename", { id: "notes.domain", element: "InvalidNote", to: "RefusedNote" })).toMatchObject({ error: { data: { rule: "rename/breaks" }, message: expect.stringMatching(/version\/minor; nothing was written/) } });
    expect(readFileSync(join(session.root, ".sherpa/ir/notes.domain.yaml"), "utf8")).toBe(before);
  }, 300_000);
});

describe("waits for a person and the inbox (0125)", () => {
  it("tells, at the periodic check, an entry of the inbox that went away, and a call that ends waiting for a person", async () => {
    const { rpc, a } = await twoClients();
    await a.ask(0, "rpc.hello", hello);
    rpc.tick(NOW());
    const entries = (await a.ask(1, "inbox.list")).result.entries;
    expect(entries.length).toBeGreaterThan(0);
    const first = entries[0];
    rpc.tick(NOW());
    expect(a.events().filter((e) => e.type === "inbox")).toEqual([]);
    expect((await a.ask(2, "question.close", { brief: first.subject, question: first.question, key: OWNER })).error).toBeUndefined();
    rpc.tick(NOW());
    const told = a.events().filter((e) => e.type === "inbox");
    expect(told).toHaveLength(1);
    expect(told[0].entries).toContainEqual(expect.objectContaining({ change: "gone", subject: first.subject, question: first.question }));
  });
});

describe("M16 over the server (0125, amended)", () => {
  it("reads the packs' settings and the release record, and tells a deadline at the periodic check once", async () => {
    const session = await briefed(undefined, { real: true });
    let deadlines: object[] = [];
    const rpc = new RpcServer(session.root, { provider: session.provider, runId: "test", now: NOW }, { checks: [{ event: "release", run: () => deadlines as any }] });
    const told: any[] = [];
    const c = rpc.connect({ send: (m) => told.push(m) });
    const ask = async (id: number, method: string, params?: unknown) => (await c.handle(call(id, method, params))) as any;
    await ask(0, "rpc.hello", hello);
    const shown = (await ask(1, "target.show", { target: "ios" })).result;
    expect(shown.targets[0].target).toBe("ios");
    expect(shown.targets[0].settings.length).toBeGreaterThan(0);
    expect(await ask(2, "target.show", { target: "ios", env: "staging" })).toMatchObject({ error: { code: -32602 } });
    expect((await ask(3, "release.show", { app: "notes.app" })).result).toMatchObject({ app: "notes.app", history: [] });
    rpc.tick(NOW());
    deadlines = [{ kind: "floor", target: "android", message: "since 2026-08-31: API 36" }];
    rpc.tick(NOW());
    rpc.tick(NOW());
    const release = told.filter((m) => m.params?.type === "release").map((m) => m.params);
    expect(release).toEqual([{ type: "release", entries: deadlines }]);
    // The default check reads the packs' floors and G5's approvals, and runs no tool.
    expect(Array.isArray((await import("../src/core/ide.js")).releaseDeadlines(session.root, NOW()))).toBe(true);
  });
});
