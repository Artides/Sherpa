import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { mutationReport } from "../src/core/interpreter/mutate.js";
import { behaviorPacket, renderPacket } from "../src/core/packets/behavior.js";
import { lintPacket } from "../src/core/packets/lint.js";
import { Words } from "../src/core/packets/words.js";
import { Workspace } from "../src/core/workspace.js";
import { EXAMPLE, IR, NOW, briefed, edit, freeze, sampleCopy, standIn } from "./support/stand-in.js";
import { approveAs, ratifiedProject } from "./support/signers.js";

const packetOf = (ws: Workspace, id: string, version?: string) => {
  const file = version ? ws.frozen.get(id)!.find((f) => f.version === version)! : ws.file(id)!;
  return { file, packet: behaviorPacket(ws, file, { assumptions: [], findings: [], highRisk: file.data["risk"]?.["level"] === "high", ...(file.kind === "feature" ? { mutation: mutationReport(ws, file) } : {}) }) };
};

describe("the behavior packet", () => {
  it("of every frozen version of the sample passes packet/language and says every condition in words", () => {
    const ws = Workspace.load(EXAMPLE);
    const seen: string[] = [];
    for (const [id, copies] of ws.frozen) {
      for (const copy of copies) {
        const { file, packet } = packetOf(ws, id, copy.version);
        expect(lintPacket(renderPacket(packet), new Words(ws, file).ids), `${id} ${copy.version}`).toEqual([]);
        expect(packet.unrendered, `${id} ${copy.version}`).toEqual([]);
        seen.push(`${id}@${copy.version}`);
      }
    }
    expect(seen.sort()).toEqual(["notes.app@0.1.0", "notes.app@0.2.0", "notes.domain@0.1.0", "notes.feature@0.1.0", "notes.feature@0.2.0", "notes.note-store@0.1.0"]);
  });

  it("tells new and changed scenarios as given, when and then, with what the interpreter computed", () => {
    const ws = Workspace.load(EXAMPLE);
    const { packet } = packetOf(ws, "notes.feature", "0.2.0");
    expect(packet.since).toBe("0.1.0");
    const story = packet.scenarios.find((s) => s.title === "A failed save can be retried")!;
    expect(story.status).toBe("changed");
    expect(story.story).toContain("When save tapped, the app asks the store to save, which fails (storage unavailable).");
    expect(story.story.some((l) => l.includes("“The note could not be saved. Try again.”"))).toBe(true);
    expect(packet.changes.find((c) => c.what === "Storage notice, on Note list")).toMatchObject({
      before: "Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed.",
      after: "Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed and it is Loaded.",
    });
  });

  it("renders the structure the interpreter runs: an inverted condition shows, though the description stayed", () => {
    const root = sampleCopy();
    const ws = Workspace.load(root);
    const file = ws.file("notes.feature")!;
    const node = file.data["screens"][0]["view"]["nodes"].find((n: any) => n.id === "emptyList");
    node.visibleWhen = "!isEmpty";
    const packet = behaviorPacket(ws, file, { assumptions: [], findings: [], highRisk: false });
    const text = renderPacket(packet);
    expect(text).toContain("Empty list (“No notes yet”) is shown when Is empty does not hold.");
  });

  it("says that a condition it cannot put in words is not said, keeps it in the references, and marks the packet", () => {
    const ws = Workspace.load(sampleCopy());
    const file = ws.file("notes.feature")!;
    file.data["screens"][0]["view"]["nodes"].find((n: any) => n.id === "emptyList").visibleWhen = 'notes.exists(n, n.title == "x")';
    const packet = behaviorPacket(ws, file, { assumptions: [], findings: [], highRisk: false });
    expect(packet.unrendered).toEqual(['notes.exists(n, n.title == "x")']);
    const text = renderPacket(packet);
    expect(text).toContain("is shown when a condition this packet cannot say in words (see the references)");
    expect(lintPacket(text, new Words(ws, file).ids)).toEqual([]);
    expect(packet.references["unrendered"]).toEqual(['notes.exists(n, n.title == "x")']);
  });
});

describe("the packet of a composition (0059 §19)", () => {
  it("says what each port serves and for how long, with the features by their titles", () => {
    // The sample with its frozen versions, so that the packet says what changes.
    const root = mkdtempSync(join(tmpdir(), "sherpa-"));
    cpSync(join(EXAMPLE, ".sherpa"), join(root, ".sherpa"), { recursive: true });
    const path = join(root, ".sherpa/ir/app.composition.yaml");
    writeFileSync(path, readFileSync(path, "utf8").replace(/scope: app\b/, "scope: feature"));
    const ws = Workspace.load(root);
    const text = renderPacket(behaviorPacket(ws, ws.file("notes.app")!, { assumptions: [], findings: [], highRisk: false }));
    const changes = text.slice(text.indexOf("## What changes"), text.indexOf("## Assumptions"));
    expect(changes).not.toContain("something");
    expect(changes).toMatch(/serves the feature .+, one instance for the life of the app/);
    expect(changes).toMatch(/serves the feature .+, a new instance each time a feature is entered/);
  });
});

describe("packet/language", () => {
  const ids = ["notes.feature", "NoteList", "retryTapped", "notes", "D-001"];
  it("refuses YAML, CEL, dotted paths and IR identifiers in the body, and nothing in the references", () => {
    const body = ["# A packet", "", "status: frozen", "- {id: a, kind: b}", "It holds when size(notes) == 0 && !isEmpty.", "See notes.feature for more.", "The screen NoteList shows retryTapped.", "A plain word: notes, retry. A decision D-001.", "", "## References", "", "NoteList retryTapped status: x == y"].join("\n");
    const found = lintPacket(body, ids).map((p) => [p.line, p.what, p.text]);
    expect(found).toEqual([
      [3, "yaml", "status: frozen"],
      [4, "yaml", "- {id: a, kind: b}"],
      [5, "cel", "size("],
      [6, "path", "notes.feature"],
      [7, "identifier", "NoteList"],
      [7, "identifier", "retryTapped"],
      [8, "identifier", "D-001"],
    ]);
  });

  it("reads quoted texts of the catalog as they are", () => {
    expect(lintPacket("It shows “Version 2.0: notes.app, a == b”.", ["notes.app"])).toEqual([]);
  });

  it("fails G2's last layer when a packet would show an identifier, and shows no packet", async () => {
    const session = await briefed();
    edit(session.root, IR("notes.domain"), (d) => (d.types[1].invariants[0].description = "Holds when size(title) > 0 && title != body."));
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.layers.at(-1)).toMatchObject({ name: "green light", status: "fail" });
    expect(result.layers.at(-1)!.diagnostics.map((d) => d.ruleId)).toEqual(["packet/language"]);
    expect(result.packet).toBeUndefined();
  });
});

describe("approving a packet", () => {
  it("an exception packet changed after the green light is no green light", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    const port = await api.gatePacket(session, "G2", "notes.note-store");
    expect((port.packet as any).exception.reasons).toContainEqual(expect.stringContaining("rung L4"));
    await approveAs(session, "G2", "notes.note-store");
    expect((await api.gateRun(session, "G2", "notes.note-store")).status).toBe("pass");
    const dir = join(session.root, ".sherpa/approvals");
    // The green light that named the port (the domain's freeze made one before it).
    const path = join(dir, (await import("node:fs")).readdirSync(dir).find((n) => n.startsWith("GL-test-") && (parse(readFileSync(join(dir, n), "utf8")).irs ?? []).some((x: { ir: string }) => x.ir === "notes.note-store"))!);
    const record = parse(readFileSync(path, "utf8"));
    record.packet.exception.reasons = ["Nothing to see here."];
    writeFileSync(path, stringify(record));
    expect((await api.gateRun(session, "G2", "notes.note-store")).status).toBe("needs-human");
  });

  it("a capability new in a version, or its purpose said in other words, is a reason a person signs (P6, M16)", async () => {
    const session = await briefed();
    await freeze(session, "notes.domain");
    edit(session.root, IR("note-store.port"), (d) => (d.capabilities = [{ capability: "background.after-restart", purpose: { en: "Keeps your notes in order after the phone restarts.", it: "Tiene in ordine le note dopo il riavvio." } }]));
    const port = await api.gatePacket(session, "G2", "notes.note-store");
    expect((port.packet as any).exception.reasons).toContainEqual("It asks the person for background after restart, new in this version.");
    expect((port.packet as any).unrendered).toEqual([]);
  });

  it("a frozen file keeps the green light its freeze recorded, though the packet now has another form", async () => {
    // The sample as it is: frozen, with the green lights of its freezes, ratified by an owner.
    const root = mkdtempSync(join(tmpdir(), "sherpa-"));
    cpSync(EXAMPLE, root, { recursive: true, filter: (from) => !/\/(\.sherpa\/cache|\.sherpa\/runs|\.swiftpm|\.build)$/.test(from) });
    ratifiedProject(root);
    const session = { root, provider: standIn(root), runId: "test", now: NOW } as api.Session;
    for (const id of ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]) {
      const result = await api.gateRun(session, "G2", id);
      expect(result.layers.at(-1), id).toMatchObject({ name: "green light", status: "pass" });
    }
  });
});
