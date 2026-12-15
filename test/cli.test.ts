import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { EXAMPLE, NOW, REPO, asDraft, edit, sampleCopy, standIn } from "./support/stand-in.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { approveAs } from "./support/signers.js";
import { OWNER, STRANGER } from "./support/signers.js";

const RECORDING = join(EXAMPLE, "fixtures", "recording.yaml");
const IDS = ["notes.domain", "notes.note-store", "notes.feature", "notes.app"];

function sherpa(root: string, args: string[], env: Record<string, string> = {}) {
  const run = spawnSync(process.execPath, [join(REPO, "node_modules", "tsx", "dist", "cli.mjs"), join(REPO, "src", "cli", "main.ts"), ...args, "--root", root], { encoding: "utf8", env: { ...process.env, ...env } });
  return { code: run.status, out: run.stdout, err: run.stderr, json: () => JSON.parse(run.stdout) };
}

const CODE_REVIEWERS = [
  { label: "g3.skill:*", output: { holds: true, quote: "", reason: "The file does what the statement asks." }, repeat: true },
  { label: "g3.risk:*", output: { findings: [] }, repeat: true },
];

describe("the recording of the sample", () => {
  it("is what the stand-in for the models answers along the whole flow", async () => {
    const root = sampleCopy({ ir: false });
    const provider = standIn(root);
    const session = { root, provider, runId: "record", now: NOW };
    await api.interviewRun(session, "notes", api.interviewFixture(join(root, "fixtures", "interview.yaml")));
    await approveAs(session, "G1", "notes");
    await api.irWrite(session, "notes");
    await api.scenarioPropose(session, "notes.feature");
    for (const id of IDS) {
      await approveAs(session, "G2", id);
      await api.irFreeze(session, id);
    }
    const text =
      "# Answers of a stand-in for the models on the notes sample, by the label of the call. Not the output of a model:\n" +
      "# test/support/stand-in.ts wrote them. Replay with SHERPA_RECORDING. Regenerate with UPDATE_FIXTURES=1 npm test.\n" +
      "# The last two answer the reviewers of the code at G3, whatever the file: the checklist holds, the high-risk review finds nothing.\n" +
      stringify({ answers: [...provider.served, ...CODE_REVIEWERS] }, { lineWidth: 0 });
    if (process.env["UPDATE_FIXTURES"]) writeFileSync(RECORDING, text);
    expect(readFileSync(RECORDING, "utf8")).toBe(text);
    expect(new Set(provider.served.map((a) => a.label)).size).toBe(provider.served.length);
  }, 60000);
});

describe("the command line", () => {
  const env = { SHERPA_RECORDING: "fixtures/recording.yaml" };

  it("takes the sample from the interview fixture to four frozen IR files, with no model", () => {
    const root = sampleCopy({ ir: false });
    const interview = sherpa(root, ["interview", "notes", "--fixture", join(root, "fixtures", "interview.yaml"), "--json"], env);
    expect(interview.code, interview.err + interview.out).toBe(0);
    expect(interview.json()).toMatchObject({ turns: 17, brief: ".sherpa/briefs/notes.brief.yaml", diagnostics: [] });

    const g1 = sherpa(root, ["gate", "run", "G1", "notes", "--json"], env);
    expect(g1.code).toBe(3);
    expect(g1.json().status).toBe("needs-human");
    const packet = sherpa(root, ["gate", "packet", "G1", "notes", "--json"], env).json().packetHash;
    expect(packet).toMatch(/^sha256:/);
    expect(sherpa(root, ["gate", "approve", "G1", "notes", "--packet", "sha256:0000", "--key", OWNER], env).err).toContain("what you were shown is not what the gate shows now");
    expect(sherpa(root, ["gate", "approve", "G1", "notes", "--packet", packet, "--key", STRANGER], env).err).toContain("is not in the approvers file");
    expect(sherpa(root, ["gate", "approve", "G1", "notes", "--packet", packet, "--key", OWNER], env).code).toBe(0);
    expect(sherpa(root, ["gate", "run", "G1", "notes"], env).out).toContain("G1 notes: pass (approval G1-notes-");

    const write = sherpa(root, ["ir", "write", "notes", "--json"], env);
    expect(write.code, write.out).toBe(0);
    for (const name of ["app.composition", "note-store.port", "notes.domain"]) {
      expect(readFileSync(join(root, ".sherpa", "ir", `${name}.yaml`), "utf8"), name).toBe(asDraft(readFileSync(join(EXAMPLE, ".sherpa", "ir", `${name}.yaml`), "utf8")));
    }
    // The writer leaves the scenarios to the scenario writer (0055, 0056), which adds them as an operation: the same data.
    expect(parse(readFileSync(join(root, ".sherpa", "ir", "notes.feature.yaml"), "utf8")).scenarios).toEqual([]);
    expect(sherpa(root, ["scenario", "propose", "notes.feature"], env).code).toBe(0);
    expect(parse(readFileSync(join(root, ".sherpa", "ir", "notes.feature.yaml"), "utf8"))).toEqual(parse(asDraft(readFileSync(join(EXAMPLE, ".sherpa", "ir", "notes.feature.yaml"), "utf8"))));
    for (const id of IDS) {
      expect(sherpa(root, ["ir", "freeze", id], env).code, id).toBe(3);
      const hash = sherpa(root, ["gate", "packet", "G2", id, "--json"], env).json().packetHash;
      expect(sherpa(root, ["gate", "approve", "G2", id, "--packet", hash, "--key", OWNER], env).code, id).toBe(0);
      const freeze = sherpa(root, ["ir", "freeze", id, "--json"], env);
      expect(freeze.code, freeze.out).toBe(0);
      expect(freeze.json().frozen).toMatchObject({ ir: id, version: "0.1.0" });
    }
    expect(sherpa(root, ["ir", "check"]).out).toContain("4 file(s), 0 finding(s)");
    const status = sherpa(root, ["status", "--json"]).json();
    expect(status.irs.map((i: any) => [i.id, i.status])).toEqual([["notes.app", "frozen"], ["notes.note-store", "frozen"], ["notes.domain", "frozen"], ["notes.feature", "frozen"]]);
    expect(status.models.calls).toBeGreaterThan(100);
    expect(status.briefs[0].openQuestions).toEqual([{ id: "Q-1", closesAt: "G4", owner: "the product owner" }]);

    const bump = sherpa(root, ["ir", "bump", "notes.feature", "patch", "--json"]);
    expect(bump.json()).toMatchObject({ version: "0.1.1", report: ".sherpa/reports/impact-notes.feature-0.1.1.yaml" });
    expect(sherpa(root, ["question", "close", "notes", "Q-1", "--by", "the product owner"]).err).toContain("--by is no longer taken");
    expect(sherpa(root, ["question", "close", "notes", "Q-1", "--key", OWNER]).out).toMatch(/closed by D-014/);
    expect(sherpa(root, ["decision", "add", "notes", "The list is sorted by title.", "--key", OWNER, "--json"]).json()).toEqual({ id: "D-015" });
  }, 120000);

  it("prints findings one per line, or as JSON, and exits 1 when a check fails", () => {
    const root = sampleCopy();
    edit(root, ".sherpa/ir/notes.domain.yaml", (d) => (d.stateMachines[0].ignored = []));
    const text = sherpa(root, ["ir", "check"]);
    expect(text.code).toBe(1);
    expect(text.out).toMatch(/^\.sherpa\/ir\/notes\.domain\.yaml:\d+:\d+ error machine\/total /m);
    const json = sherpa(root, ["ir", "check", "--json"]).json();
    expect(json.ok).toBe(false);
    expect(json.diagnostics[0]).toMatchObject({ file: ".sherpa/ir/notes.domain.yaml", severity: "error", ruleId: "machine/total", range: { start: { line: expect.any(Number), character: expect.any(Number) } } });
  });

  it("links, draws and computes without a model", () => {
    const root = sampleCopy();
    expect(sherpa(root, ["ir", "link", "--json"]).json()).toEqual({ changed: [] });
    expect(sherpa(root, ["ir", "graph", "notes.domain"]).out).toContain("stateDiagram-v2");
    expect(sherpa(root, ["ir", "graph", "--json"]).json()).toMatchObject({ ok: true, problems: [] });
    expect(sherpa(root, ["ir", "view", "--json"]).json().written.length).toBe(5);
    expect(JSON.parse(sherpa(root, ["ir", "vectors", "notes.feature"]).out).scenarios.length).toBe(12);
  });

  it("exits 3 on a file that waits for an answer, and lists what waits in the inbox", () => {
    const root = sampleCopy();
    mkdirSync(join(root, ".sherpa/questions"), { recursive: true });
    writeFileSync(join(root, ".sherpa/questions/notes.feature.yaml"), stringify([{ finding: "g2.rule:TR-2:loadError", question: "Does a failed load offer a retry?", options: ["yes", "no"], default: "yes", at: new Date().toISOString() }]));
    const waiting = sherpa(root, ["ir", "freeze", "notes.feature", "--json"]);
    expect(waiting.code).toBe(3);
    expect(waiting.json()).toMatchObject({ status: "waiting", subject: "notes.feature", questions: [{ id: "g2.rule:TR-2:loadError" }] });
    expect(sherpa(root, ["inbox", "list"]).out).toMatch(/^sample-developer: notes.feature g2.rule:TR-2:loadError open, due \d{4}-\d{2}-\d{2}: Does a failed load offer a retry\?$/m);
    expect(sherpa(root, ["inbox", "notify"]).out).toMatch(/no notify.command in your settings: \d+ event\(s\) not told/);
  });

  it("exits 2 on a command it does not know, 4 when a run pauses and 5 when a call is refused", () => {
    const root = sampleCopy();
    expect(sherpa(root, ["ir", "explode"]).code).toBe(2);
    expect(sherpa(root, ["gate", "approve", "G1", "notes"]).err).toContain("--packet is required");
    expect(sherpa(root, ["gate", "approve", "G1", "notes", "--by", "someone"]).err).toContain("--by is gone");
    const fixture = ["interview", "notes", "--fixture", join(root, "fixtures", "interview.yaml"), "--json"];
    edit(root, ".sherpa/config.yaml", (c) => (c.budgets.run = 0.000001));
    const paused = sherpa(root, fixture, env);
    expect(paused.code).toBe(4);
    expect(paused.json()).toMatchObject({ status: "paused", reason: "budget" });
    edit(root, ".sherpa/config.yaml", (c) => (c.budgets.run = 5));
    rmSync(join(root, ".sherpa", "briefs"), { recursive: true, force: true });
    edit(root, "fixtures/interview.yaml", (f) => (f.request = `${f.request} Write to jane.doe@example.com.`));
    const refused = sherpa(root, fixture, env);
    expect(refused.code).toBe(5);
    expect(refused.json()).toMatchObject({ status: "refused", reason: "redaction" });
    const logs = readdirSync(join(root, ".sherpa", "runs")).map((name) => readFileSync(join(root, ".sherpa", "runs", name), "utf8")).join("");
    expect(logs).toContain('"reason":"redaction"');
    expect(logs).not.toContain("jane.doe");
  }, 60000);

  it("drift, metrics, eval --check and status answer in JSON on the sample as it is committed, and a hand edit is drift", () => {
    // The sample itself, frozen and generated, without what a machine adds to it.
    const root = mkdtempSync(join(tmpdir(), "sherpa-cli-"));
    cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs)|\.swiftpm|\.build|build|\.gradle)$/.test(from) });
    const clean = sherpa(root, ["drift", "--json"]);
    expect(clean.code, clean.out).toBe(0);
    expect(clean.json()).toEqual({ ok: true, entries: [] });
    const status = sherpa(root, ["status", "--json"]).json();
    expect(Object.keys(status.targets).sort()).toEqual(["android", "ios"]);
    expect(status.targets.ios.states).toEqual({ current: status.targets.ios.units.total });
    expect(status.targets.android.states).toEqual({ current: status.targets.android.units.total });
    // The sample does not sign its acts (0179): its approval records count, bound to what they name (S0-09 said `recorded`).
    expect(status.irs.every((i: any) => i.status === "frozen" && /^G2-/.test(i.g2) && i.recorded === undefined)).toBe(true);

    const file = join(root, "generated/ios/Sources/NotesFeature/Errors.swift");
    const written = readFileSync(file, "utf8");
    writeFileSync(file, `${written}// by hand\n`);
    const drifted = sherpa(root, ["drift", "--target", "ios", "--json"]);
    expect(drifted.code).toBe(1);
    expect(drifted.json().entries).toMatchObject([{ target: "ios", path: "generated/ios/Sources/NotesFeature/Errors.swift", state: "edited", restorable: true }]);
    // A switch takes no value: the word after it is still read.
    const restored = sherpa(root, ["drift", "--restore", "--target", "ios", "--json"]);
    expect(restored.code, restored.out + restored.err).toBe(0);
    expect(readFileSync(file, "utf8")).toBe(written);

    const metrics = sherpa(root, ["metrics", "--json"]);
    expect(metrics.code).toBe(0);
    expect(metrics.json()).toMatchObject({ runs: 0, total: { calls: 0, costUsd: 0 } });
    const check = sherpa(root, ["eval", "--check", "--json"]);
    expect(check.json().cases).toEqual(["notes-brief-merge-stable", "notes-diff-questions", "notes-generate", "notes-interview-delta", "notes-interview-vague", "notes-ir-propose-beside-frozen", "notes-probe-seeded", "notes-repair-seeded", "notes-revise-seeded", "notes-risk-cancel-while-saving", "notes-risk-double-submit", "notes-risk-lifecycle-bypass", "notes-risk-list-order", "notes-risk-port-id-not-kept", "notes-risk-port-status-not-kept", "notes-risk-port-stores-drafts", "notes-risk-port-timeout-stores", "notes-risk-seeded", "notes-risk-storage-claim", "notes-risk-wait-forever", "notes-scenario-blind", "notes-verifier-labels", "notes-verify-skill-seeded", "notes-write-golden"]);
    // The sample's baseline is not signed yet: G0 blocks every role, and says why.
    const blocked = sherpa(root, ["eval", "--blocked", "--json"]);
    expect(blocked.code).toBe(1);
    expect(Object.keys(blocked.json())).toContain("implementer");
    // D1 (0071): on the sample as committed, generating again would write nothing and call no model.
    const replay = sherpa(root, ["replay", "--json"]);
    expect(replay.code, replay.out + replay.err).toBe(0);
    expect(replay.json()).toMatchObject({ ok: true, drift: [], targets: [{ target: "android", wouldWrite: [], wouldCall: [] }, { target: "ios", wouldWrite: [], wouldCall: [] }] });
    expect(sherpa(root, ["hand", "list", "--json"]).json()).toEqual({ records: [], counts: {} });
    expect(sherpa(root, ["hand", "frob"]).code).toBe(2);
    expect(sherpa(root, ["hand", "adopt", "generated/ios/Sources/NotesFeature/Errors.swift", "--target", "ios", "--rung", "top"]).code).toBe(2);
    const declared = sherpa(root, ["hand", "declare", "nowhere.swift", "--target", "ios", "--json"]);
    expect(declared.code).toBe(1);
    expect(declared.json().message).toMatch(/no unit of ios writes nowhere.swift/);
    const views = sherpa(root, ["ir", "views", "notes.feature"]);
    expect(views.code).toBe(0);
    expect(views.json()).toMatchObject({ ir: "notes.feature", language: "en" });
    expect(sherpa(root, ["policy", "show", "notes.feature", "--gate", "G3", "--target", "ios", "--json"]).json()).toEqual([]);
    expect(sherpa(root, ["policy", "show", "notes.feature", "--gate", "G2"]).code).toBe(2);
    expect(sherpa(root, ["generate", "--target", "ios", "--proof"]).code).toBe(2);
    const unknown = sherpa(root, ["eval", "--keep", "--accept", "--key", OWNER, "--case", "nothing", "--json"]);
    expect(unknown.code).toBe(1);
    expect(unknown.json().message).toMatch(/there is no eval case nothing/);
  }, 240000);

  it("opens a change from a diff of the committed sample's code and shows it, with no model", () => {
    const root = mkdtempSync(join(tmpdir(), "sherpa-cli-"));
    cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs)|\.swiftpm|\.build|build|\.gradle)$/.test(from) });
    const model = "Sources/NotesFeature/NoteEditModel.swift";
    const before = readFileSync(join(root, "generated/ios", model), "utf8");
    const after = before.replace("      failure = nextFailure\n", '      failure = ""\n');
    expect(after).not.toBe(before);
    writeFileSync(join(root, "generated/ios", model), after);
    const patch = join(root, "edit.patch");
    writeFileSync(patch, unifiedDiff(model, before, after));

    expect(sherpa(root, ["flow", "open", "ios"]).code).toBe(2);
    const opened = sherpa(root, ["flow", "open", "ios", "--diff-file", patch, "--intent", "Changing the title clears any failure.", "--json"]);
    expect(opened.code, opened.out + opened.err).toBe(0);
    expect(opened.json()).toMatchObject({ id: "CH-1", target: "ios", ir: "notes.feature", arm: "reader", status: "open", given: "Changing the title clears any failure.", files: [model] });
    // One change at a time on an IR.
    expect(sherpa(root, ["change", "open", "ios", "--diff-file", patch]).code).toBe(1);

    const shown = sherpa(root, ["flow", "show", "CH-1", "--json"]);
    expect(shown.code, shown.err).toBe(0);
    expect(shown.err).not.toMatch(/deprecated/);
    // The flow says where it stands and what runs next; nobody must act yet.
    const status = sherpa(root, ["flow", "status", "CH-1", "--json"]);
    expect(status.code, status.err).toBe(0);
    expect(status.json()).toMatchObject({ id: "CH-1", flow: "B", mode: "code", phase: "diff", next: "read", waiting: null, change: { id: "CH-1" } });
    // The 1.0 command stays one version, and says it goes.
    const old = sherpa(root, ["change", "show", "CH-1", "--json"]);
    expect(old.code).toBe(0);
    expect(old.err).toMatch(/"sherpa change" is deprecated; it is "sherpa flow"/);
    expect(shown.json()).toMatchObject([{ id: "CH-1", status: "open", questions: [], rounds: [] }]);
    expect(sherpa(root, ["change", "show"]).out).toMatch(/^CH-1 on ios: notes\.feature from \S+, reader arm, open$/m);
    expect(sherpa(root, ["change", "resolve", "CH-1", "Q1", "maybe"]).code).toBe(2);
    expect(sherpa(root, ["change", "frob", "CH-1"]).code).toBe(2);
    expect(sherpa(root, ["change", "packet", "CH-1", "--json"]).json().message).toMatch(/no new scenario to sign/);
    const table = sherpa(root, ["e1", "table", "--json"]);
    expect(table.code, table.err).toBe(0);
    expect(table.json().rows).toMatchObject([{ change: "CH-1", status: "open" }]);
  }, 120000);

  it("refuses to run a model role on a model that is not pinned", () => {
    const root = sampleCopy();
    edit(root, ".sherpa/config.yaml", (c) => (c.roles.interviewer.model = "claude-opus-9"));
    const run = sherpa(root, ["interview", "notes", "--request", "Notes."], env);
    expect(run.code).toBe(1);
    expect(run.err).toMatch(/config\/unknown-model/);
    expect(existsSync(join(root, ".sherpa", "runs"))).toBe(false);
  });
});
