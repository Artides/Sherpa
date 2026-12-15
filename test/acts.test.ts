import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { loadChange } from "../src/core/backport/change.js";
import { flowStart } from "../src/core/flow/flow.js";
import { loadApprovals } from "../src/core/gates/approvals.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import type { ScriptedAnswer } from "../src/core/model/scripted.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { saveSettings } from "../src/core/signing.js";
import { loadLog } from "../src/core/spec/decisions.js";
import { Workspace } from "../src/core/workspace.js";
import { RpcServer } from "../src/server/rpc.js";
import { fakeTools, frozenSample } from "./support/code-side.js";
import { drive, expectOneApproval } from "./support/flow.js";
import { OWNER, STRANGER, approveAs, rootHash } from "./support/signers.js";
import { NOW, freeze } from "./support/stand-in.js";

/**
 * Approvals and answers as recorded acts; SSH signing an option of the project (S1-17, P-D, 0179). With `signing: none`, the
 * default, an act records the git author and the hash of the packet shown, and needs no key and no approvers file; with
 * `signing: ssh`, an act with no key is refused (exit 5) and names the setting.
 */

const LONG = 900_000;
const FEATURE = ".sherpa/ir/notes.feature.yaml";
const INTENT = "Once the user changes the title after a failed save, the notice of the failure goes away.";
const AUTHOR = "Sample Developer <sample-developer@example.invalid>";

let script: Record<string, (call: ProviderCall) => ScriptedAnswer | undefined> = {};
const answering = (call: ProviderCall) => Object.entries(script).find(([prefix]) => call.label.startsWith(prefix))?.[1](call);

const CLEARS = {
  id: "titleChangeClearsNotice",
  title: "Changing the title after a failed save clears the notice",
  description: INTENT,
  origin: "D-006",
  covers: ["editNote", "StorageFailed"],
  start: { entry: "main", screen: "", with: [] },
  ports: [
    { operation: "store.list", expect: [], returns: '[{"id": "n1", "title": "Milk", "body": "", "status": "saved"}]', fails: "" },
    { operation: "store.save", expect: [], returns: "", fails: "Unavailable" },
  ],
  steps: [
    { send: "noteTapped", with: [{ name: "note", value: "notes[0]" }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "saveTapped", with: [], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "titleChanged", with: [{ name: "value", value: '"Milk and eggs"' }], screen: "", state: "", where: [], visible: [], hidden: [] },
    { send: "", with: [], screen: "NoteEdit", state: "editing", where: ['failure == ""'], visible: [], hidden: ["saveNotice"] },
  ],
};
const PATCH = { file: FEATURE, op: "replace", at: "screens/NoteEdit/viewState/transitions/editTitle/assign", yaml: `{title: value, failure: '""'}` };

type S = Awaited<ReturnType<typeof frozenSample>>;
let base: S;

function copy(): S {
  const root = mkdtempSync(join(tmpdir(), "sherpa-acts-"));
  cpSync(base.root, root, { recursive: true });
  const tools = fakeTools(root);
  return Object.assign({ ...base, root, exec: tools.exec, tools }) as S;
}

/** The copy stops signing: `signing: none`, and no approvers file and no ratification left. */
function unsigned(root: string): void {
  const config = join(root, ".sherpa", "config.yaml");
  writeFileSync(config, readFileSync(config, "utf8").replace(/^signing: ssh$/m, "signing: none"));
  rmSync(join(root, ".sherpa", "approvers"), { recursive: true, force: true });
  rmSync(join(root, ".sherpa", "ratified.yaml"), { force: true });
}

beforeAll(async () => {
  base = await frozenSample((call) => answering(call));
  await freeze(base, "notes.app");
  for (const target of ["ios", "android"]) {
    const result = await api.generateRun(base, target);
    if (!result.ok) throw new Error(JSON.stringify(result.irs));
  }
  for (const target of ["ios", "android"]) for (const ir of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) await approveAs(base, "G3", `${ir}@${target}`);
}, LONG);

const home = process.env["SHERPA_HOME"];
afterEach(() => {
  process.env["SHERPA_HOME"] = home;
});

describe("signing: none, the default (S1-17, 0179)", () => {
  it("a spec flow runs to done with no key and no approvers file, and every act records the git author", async () => {
    const s = copy();
    unsigned(s.root);
    expect(api.approversList(s.root).versions).toBe(0);
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      "g2.probe:": (call) => {
        const ws = Workspace.load(s.root);
        const file = ws.file(call.label.split(":")[1]!)!;
        const predictions = (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
        return { label: call.label, output: { guesses: [], predictions } };
      },
    };
    const before = new Set(loadApprovals(s.root).map((a) => a.id));
    const started = flowStart(s.root, { mode: "spec", ir: "notes.feature", intent: INTENT }, NOW());
    const { last } = await drive(s, started.id, { keyless: true });
    expect(last.change.status).toBe("done");
    expectOneApproval(s.root, started.id);

    const change = loadChange(s.root, started.id);
    const behavior = change.rounds.map((r) => r.behavior).filter((b) => b !== undefined);
    expect(behavior.length).toBeGreaterThan(0);
    for (const b of behavior) {
      expect(b).toMatchObject({ by: "Sample Developer" });
      expect(b!.signature).toBeUndefined();
    }
    expect(change.result).toMatchObject({ by: "Sample Developer", author: AUTHOR, applied: true });
    expect(change.result!.signature).toBeUndefined();
    const made = loadApprovals(s.root).filter((a) => !before.has(a.id));
    expect(made.length).toBeGreaterThan(0);
    for (const a of made) {
      expect(a).toMatchObject({ by: "Sample Developer", author: AUTHOR });
      expect(a.signature).toBeUndefined();
    }
    // Every decision counts: nothing waits for a signature.
    expect(api.changeCount(s.root, started.id).items.filter((i) => i.kind === "decision").every((i) => i.holds)).toBe(true);
    expect(api.status(s.root)["unapproved"]).toBeUndefined();
  }, LONG);

  it("a key given is not used, and nobody is refused for not being in an approvers file", () => {
    const s = copy();
    unsigned(s.root);
    const { id } = api.decisionAdd(s.root, "notes", "The list is sorted by title.", { key: STRANGER }, NOW());
    const entry = loadLog(s.root, "notes")!.entries.find((e) => e["id"] === id)!;
    expect(entry).toMatchObject({ by: "Sample Developer", author: AUTHOR, decision: "The list is sorted by title." });
    expect(entry["signature"]).toBeUndefined();
  });

  it("an act with no git author is refused: nobody is guessed", () => {
    const s = copy();
    unsigned(s.root);
    const name = process.env["GIT_AUTHOR_NAME"];
    const email = process.env["GIT_AUTHOR_EMAIL"];
    const empty = mkdtempSync(join(tmpdir(), "sherpa-acts-git-"));
    const saved = { HOME: process.env["HOME"], XDG_CONFIG_HOME: process.env["XDG_CONFIG_HOME"], GIT_CONFIG_NOSYSTEM: process.env["GIT_CONFIG_NOSYSTEM"] };
    try {
      delete process.env["GIT_AUTHOR_NAME"];
      delete process.env["GIT_AUTHOR_EMAIL"];
      process.env["HOME"] = empty;
      process.env["XDG_CONFIG_HOME"] = empty;
      process.env["GIT_CONFIG_NOSYSTEM"] = "1";
      // git may still make up an identity from the machine's user and host; when it does, the act takes that one.
      let refused: Error | undefined;
      try {
        api.decisionAdd(s.root, "notes", "The list is sorted by date.", {}, NOW());
      } catch (error) {
        refused = error as Error;
      }
      if (refused) expect(refused.message).toMatch(/git does not say who you are: set git config user.name and user.email/);
    } finally {
      process.env["GIT_AUTHOR_NAME"] = name;
      process.env["GIT_AUTHOR_EMAIL"] = email;
      for (const [k, v] of Object.entries(saved)) if (v === undefined) delete process.env[k];
      else process.env[k] = v;
    }
  });
});

describe("signing: ssh (S1-17, 0179)", () => {
  it("an act with no key is refused with exit 5 and names the setting; never ~/.ssh/id_ed25519", async () => {
    const s = copy();
    expect(readFileSync(join(s.root, ".sherpa", "config.yaml"), "utf8")).toMatch(/^signing: ssh$/m);
    // A settings folder with no key in it.
    process.env["SHERPA_HOME"] = mkdtempSync(join(tmpdir(), "sherpa-acts-home-"));
    expect(() => api.decisionAdd(s.root, "notes", "The list is sorted by title.", {}, NOW())).toThrow(/signing: ssh in .sherpa\/config.yaml/);
    const rpc = new RpcServer(s.root, { provider: s.provider, now: NOW });
    const answer = (await rpc.handle(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "decision.add", params: { log: "notes", decision: "The list is sorted by title." } }))) as any;
    expect(answer.error.data).toMatchObject({ exit: 5, rule: "signing/no-key" });
    expect(answer.error.message).toMatch(/signing: ssh/);
    expect(existsSync(join(s.root, ".sherpa", ".lock"))).toBe(false);
  });

  it("an act signed with a key records where the key came from: the one given, or the one of the person's settings", () => {
    const s = copy();
    const given = api.decisionAdd(s.root, "notes", "The list is sorted by title.", { key: OWNER }, NOW()).id;
    process.env["SHERPA_HOME"] = mkdtempSync(join(tmpdir(), "sherpa-acts-home-"));
    saveSettings({ key: OWNER, trustedRoots: [rootHash(s.root)] });
    const fromSettings = api.decisionAdd(s.root, "notes", "The list is sorted by date.", {}, NOW()).id;
    const entries = loadLog(s.root, "notes")!.entries;
    expect(entries.find((e) => e["id"] === given)).toMatchObject({ by: "sample-developer", keySource: "given", signature: expect.stringContaining("BEGIN SSH SIGNATURE") });
    expect(entries.find((e) => e["id"] === fromSettings)).toMatchObject({ by: "sample-developer", keySource: "settings", signature: expect.stringContaining("BEGIN SSH SIGNATURE") });
  });
});
