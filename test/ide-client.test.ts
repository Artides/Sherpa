import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { describe, expect, it } from "vitest";
import { IdeClient, RpcError, flowSequence } from "../scripts/ide-client.js";
import { unifiedDiff } from "../src/core/backport/diff.js";
import { runScenarios } from "../src/core/interpreter/run.js";
import type { ScriptedAnswer } from "../src/core/model/scripted.js";
import type { ProviderCall } from "../src/core/model/types.js";
import { Workspace } from "../src/core/workspace.js";
import { RpcServer } from "../src/server/rpc.js";
import { serveStdio } from "../src/server/serve.js";
import { frozenSample } from "./support/code-side.js";
import { NOW, freeze } from "./support/stand-in.js";
import { OWNER } from "./support/signers.js";

const GEN = "generated/ios";
const MODEL = "Sources/NotesFeature/NoteEditModel.swift";
const FEATURE = ".sherpa/ir/notes.feature.yaml";

let script: Record<string, (call: ProviderCall) => ScriptedAnswer | undefined> = {};
const answering = (call: ProviderCall) => Object.entries(script).find(([prefix]) => call.label.startsWith(prefix))?.[1](call);

/** The scenario the writer answers with for the change: after a failed save, a new title clears the notice. */
const CLEARS = {
  id: "titleChangeClearsNotice",
  title: "Changing the title after a failed save clears the notice",
  description: "Once the user changes the title after a failed save, the notice of the failure goes away.",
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

describe("an IDE client with no CLI, through sherpa serve (M15's acceptance)", () => {
  it("runs flow B from the hand edit to G4 by flow.status and flow.next, every signature over the server, and cancels a long call", async () => {
    const s = await frozenSample((call) => answering(call));
    await freeze(s, "notes.app");
    const rpc = new RpcServer(s.root, { provider: s.provider, runId: "ide", now: NOW, exec: s.tools.exec });
    const [input, output] = [new PassThrough(), new PassThrough()];
    const served = serveStdio(rpc, input, output);
    const client = IdeClient.overStreams(output, input);
    expect((await client.hello()).protocol).toBe("1.1.0");

    // The first generation, cancelled at its first model call; then run again to its end.
    let cancel: Promise<any> | undefined;
    const long = client.send("generate.run", { target: "ios" });
    client.on((e) => {
      if (!cancel && e["type"] === "progress" && e["request"] === long.id) cancel = client.call("rpc.cancel", { id: long.id });
    });
    const stopped = await long.answer.then(
      () => undefined,
      (e: RpcError) => e,
    );
    expect(stopped).toBeInstanceOf(RpcError);
    expect(stopped).toMatchObject({ code: -32800, data: { cancelled: true, exit: 4 } });
    expect(await cancel).toMatchObject({ state: "running" });
    expect(client.events.filter((e) => e["request"] === long.id && e["type"] === "stage").map((e) => e["phase"])).toEqual(["started", "cancelled"]);
    expect((await client.call("generate.run", { target: "ios" })).ok).toBe(true);

    // The person's edit of the editor's code.
    const path = join(s.root, GEN, MODEL);
    const before = readFileSync(path, "utf8");
    const after = before.replace('let _ = "editTitle"\n', 'let _ = "editTitle"\nfailure = ""\n');
    writeFileSync(path, after);
    script = {
      "scenario.propose:": (call) => ({ label: call.label, output: { scenarios: [CLEARS] } }),
      "ir.revise.repair:": (call) => ({ label: call.label, output: { answers: [], operations: [PATCH] } }),
      // The stand-in's probe reads the sample it was made on; on this copy it predicts from the copy's draft.
      "g2.probe:": (call) => {
        const ws = Workspace.load(s.root);
        const predictions = runScenarios(ws, ws.file("notes.feature")!).map((r) => ({ scenario: r.id, steps: r.records.filter((rec) => rec.action.kind !== "expect").map((rec, step) => ({ step, screen: rec.screen, state: rec.state })) }));
        return { label: call.label, output: { guesses: [], predictions } };
      },
    };
    const intent = "Once the user changes the title after a failed save, the notice of the failure goes away.";
    const done = await flowSequence(client, { start: { mode: "code", target: "ios", diff: unifiedDiff(MODEL, before, after) }, key: OWNER, answer: () => "Yes, keep it", intent });
    // Flow B, driven by the status alone: the diff, the backport (to its confirmed scenarios and G2), the green light, G4.
    expect(done).toMatchObject({ phase: "done", status: "done", phases: ["diff", "backport", "green-light", "g4", "done"] });
    const methods = (done["steps"] as { method: string }[]).map((x) => x.method);
    expect(methods[0]).toBe("flow.start");
    expect(new Set(methods)).toEqual(new Set(["flow.start", "flow.next", "flow.answer", "flow.intent", "flow.confirm", "flow.greenLight"]));
    // The person confirms the scenarios (an answer) and gives one green light, each over the packet the status showed (0183).
    expect(methods.filter((m) => m === "flow.confirm").length).toBe(1);
    expect(methods.filter((m) => m === "flow.greenLight").length).toBe(1);
    expect(done["count"]).toMatchObject({ decisions: 1 });
    // Every signature was made on this machine with a key named by its path: nothing of it went back to the client.
    expect(JSON.stringify(client.events)).not.toMatch(/PRIVATE KEY/);
    const state = await client.call("workspace.state");
    expect(state.changes[0]).toMatchObject({ status: "done" });
    input.end();
    await served;
  }, 900_000);
});
