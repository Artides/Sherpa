import { execFile } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { beforeAll, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { loadChange, nextChangeId } from "../src/core/backport/change.js";
import { derivedNames } from "../src/core/change/refactor.js";
import { flowStatus } from "../src/core/flow/flow.js";
import { replay } from "../src/core/ir/operations.js";
import type { Provider } from "../src/core/model/types.js";
import { RpcServer } from "../src/server/rpc.js";
import { Workspace } from "../src/core/workspace.js";
import { fakeTools, frozenSample, type FakeTools } from "./support/code-side.js";
import { drive, expectOneApproval } from "./support/flow.js";
import { approveAs } from "./support/signers.js";
import { NOW, freeze } from "./support/stand-in.js";

/**
 * A person never edits the IR (S1-18, T9): `ir.edit` and `ir.rename` are neither methods nor commands. A rename is proposed as
 * a spec flow: `flow.preview` shows what it would change and the derived names to tick, and the engine makes it, with no model
 * call, as the flow's IR step; G2, the one Result and G4 follow as for any spec flow.
 */

const LONG = 900_000;
const REPO = process.cwd();
type S = Awaited<ReturnType<typeof frozenSample>> & { tools: FakeTools };

let base: Awaited<ReturnType<typeof frozenSample>>;

beforeAll(async () => {
  base = await frozenSample();
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(base, "G3", `${ir}@${target}`);
}, LONG);

function copy(): S {
  const root = mkdtempSync(join(tmpdir(), "sherpa-refactor-test-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S;
}

const ask = async (rpc: RpcServer, method: string, params?: unknown): Promise<any> => rpc.handle(JSON.stringify({ jsonrpc: "2.0", id: 1, method, ...(params ? { params } : {}) }));

/** The bytes of `.sherpa`, by path, without the run logs and the caches: what a preview must leave as it was. */
function spec(root: string): Record<string, string> {
  const out: Record<string, string> = {};
  const walk = (rel: string) => {
    for (const entry of readdirSync(join(root, rel), { withFileTypes: true })) {
      const path = `${rel}/${entry.name}`;
      if (/^\.sherpa\/(runs|cache)$/.test(path)) continue;
      if (entry.isDirectory()) walk(path);
      else out[path] = readFileSync(join(root, path), "utf8");
    }
  };
  walk(".sherpa");
  return out;
}

describe("no direct IR edit by a person; a rename is a spec flow (S1-18, T9)", () => {
  it("ir.edit and ir.rename are no methods and no commands", async () => {
    const s = copy();
    const rpc = new RpcServer(s.root, { provider: s.provider, exec: s.tools.exec, now: NOW });
    expect((await ask(rpc, "ir.edit", { id: "notes.feature", operations: [] })).error).toMatchObject({ code: -32601 });
    expect((await ask(rpc, "ir.rename", { id: "notes.feature", element: "NotEditable", to: "ReadOnly" })).error).toMatchObject({ code: -32601 });
    const cli = await promisify(execFile)(join(REPO, "node_modules/.bin/tsx"), [join(REPO, "src/cli/main.ts"), "ir", "rename", "notes.feature", "NotEditable", "ReadOnly", "--root", s.root], { cwd: REPO }).then(
      () => 0,
      (e: { code: number }) => e.code,
    );
    expect(cli).toBe(2);
    expect(readFileSync(join(s.root, ".sherpa/ir/notes.feature.yaml"), "utf8")).toContain("NotEditable");
  }, LONG);

  it("flow.preview tells every value a rename changes, the versions it opens and the derived names to tick; it writes nothing", async () => {
    const s = copy();
    const rpc = new RpcServer(s.root, { provider: s.provider, exec: s.tools.exec, now: NOW });
    const before = spec(s.root);
    const asked = await ask(rpc, "flow.preview", { ir: "notes.domain", refactor: { kind: "rename", element: "NoteLifecycle", to: "NoteLife" } });
    expect(asked.error).toBeUndefined();
    const shown = asked.result;
    // NoteLifecycle is what the domain provides: a major version; the feature names it, and opens a version too.
    expect(shown.versions).toContainEqual({ ir: "notes.domain", from: "0.1.0", to: "1.0.0" });
    expect(shown.versions.map((v: any) => v.ir)).toContain("notes.feature");
    expect(shown.changed.some((c: any) => c.file === ".sherpa/ir/notes.feature.yaml" && /domain\.NoteLife\b/.test(c.after))).toBe(true);
    expect(shown.prose.length).toBeGreaterThan(0);
    // The names that come from an element's, with the same part renamed and the case kept, to tick.
    expect(derivedNames(Workspace.load(s.root), "notes.domain", "Note", "Memo")).toEqual(
      expect.arrayContaining([
        { element: "NoteStatus", to: "MemoStatus" },
        { element: "NoteLifecycle", to: "MemoLifecycle" },
        { element: "InvalidNote", to: "InvalidMemo" },
      ]),
    );
    expect(derivedNames(Workspace.load(s.root), "notes.feature", "NoteEdit", "NoteEditor")).toEqual([]);
    // A rename the checks would refuse is refused by the preview, before any flow: Note alone leaves the domain broken.
    expect((await ask(rpc, "flow.preview", { ir: "notes.domain", refactor: { kind: "rename", element: "Note", to: "Memo" } })).error).toMatchObject({ data: { rule: "rename/breaks" } });
    // Refused as the flow would be: a name that is not derived, and something that is not a top-level element.
    expect((await ask(rpc, "flow.preview", { ir: "notes.feature", refactor: { kind: "rename", element: "NotEditable", to: "ReadOnly", derived: [{ element: "LoadFailed", to: "X" }] } })).error).toMatchObject({ data: { rule: "rename/not-derived", exit: 5 } });
    expect((await ask(rpc, "flow.preview", { ir: "notes.domain", refactor: { kind: "rename", element: "title", to: "heading" } })).error).toMatchObject({ data: { rule: "rename/not-element" } });
    expect((await ask(rpc, "flow.preview", { ir: "notes.domain", refactor: { kind: "move" } })).error).toMatchObject({ code: -32602 });
    expect(spec(s.root)).toEqual(before);
  }, LONG);

  it("a refused refactor opens no flow; an accepted one is renamed by the engine with no model call, then goes to done like any spec flow", async () => {
    const s = copy();
    let calls = 0;
    const counted: Provider = { id: s.provider.id, capabilities: s.provider.capabilities, call: (c) => ((calls += 1), s.provider.call(c)) };
    const session = { ...s, provider: counted, exec: s.tools.exec };
    const rpc = new RpcServer(s.root, { provider: counted, exec: s.tools.exec, now: NOW });
    const first = nextChangeId(s.root);
    expect((await ask(rpc, "flow.start", { mode: "spec", ir: "notes.feature", refactor: { kind: "rename", element: "title", to: "heading" } })).error).toMatchObject({ data: { rule: "rename/not-element" } });
    expect(nextChangeId(s.root)).toBe(first);
    const started = (await ask(rpc, "flow.start", { mode: "spec", ir: "notes.feature", refactor: { kind: "rename", element: "NotEditable", to: "ReadOnly" } })).result;
    expect(started).toMatchObject({ id: first, mode: "spec", entry: "refactor", status: "open", from: "0.1.0", refactor: { kind: "rename", element: "NotEditable", to: "ReadOnly" } });
    expect(flowStatus(s.root, first, NOW())).toMatchObject({ phase: "ir", next: "refactor", waiting: null });
    // The engine's IR step: no model call, the draft written by recorded operations.
    expect((await ask(rpc, "flow.next", { id: first })).result.ran).toBe("refactor");
    expect(calls).toBe(0);
    const draft = Workspace.load(s.root).file("notes.feature")!;
    expect(draft.data["status"]).toBe("draft");
    expect(draft.version).toBe("0.2.0");
    expect(draft.source.text).toMatch(/\bReadOnly\b/);
    expect(draft.source.text).not.toMatch(/\bNotEditable\b/);
    expect(replay(s.root, ".sherpa/ir/notes.feature.yaml").ok).toBe(true);
    expect(loadChange(s.root, first)).toMatchObject({ status: "revised", irs: ["notes.feature"] });
    // Then as any spec flow: G2, the one Result, G4.
    const { last } = await drive(session, first);
    expect({ phase: last.phase, waiting: last.waiting }).toEqual({ phase: "done", waiting: null });
    expectOneApproval(s.root, first);
    const ws = Workspace.load(s.root);
    expect(ws.file("notes.feature")).toMatchObject({ version: "0.2.0" });
    expect(ws.file("notes.feature")!.data["status"]).toBe("frozen");
    expect(loadChange(s.root, first).steps).toContain("refactor");
    expect(existsSync(join(s.root, ".sherpa/changes", first, "apply"))).toBe(false);
  }, LONG);
});
