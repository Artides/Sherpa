import { describe, expect, it } from "vitest";
import { parseCatalog, parseCsv, placeholders } from "../src/core/assets/csv.js";
import { Cel } from "../src/core/cel/cel.js";
import { Interpreter, runScenarios } from "../src/core/interpreter/run.js";
import { irHash, snapshotOf } from "../src/core/ir/link.js";
import { Workspace } from "../src/core/workspace.js";
import { EXAMPLE, IR, edit, sampleCopy } from "./support/stand-in.js";

const ws = Workspace.load(EXAMPLE);
const domain = ws.file("notes.domain")!;
const feature = ws.file("notes.feature")!;

describe("CEL in the core", () => {
  const cel = new Cel(ws.resolver(domain));
  const scope = { note: "Note", limit: "int" };
  const note = { id: "n1", title: "Milk", body: "", status: "saved" };

  it("type-checks an expression against the declared types", () => {
    expect(cel.check("size(note.title) <= limit", scope)).toEqual({ ok: true, type: "bool" });
    expect(cel.check("note.title + 1", scope).ok).toBe(false);
    expect(cel.check("note.titel", scope).ok).toBe(false);
    expect(cel.check("nobody.title", scope).ok).toBe(false);
    expect(cel.check("size(note.title) <=", scope).ok).toBe(false);
  });

  it("says when an expression has another type than the one expected", () => {
    expect(cel.expects("size(note.title)", scope, "int")).toBeUndefined();
    expect(cel.expects("size(note.title)", scope, "bool")).toMatch(/int/);
  });

  it("evaluates on JSON values and gives JSON back", () => {
    expect(cel.evaluate("size(note.title) <= limit", scope, { note, limit: 120 })).toBe(true);
    expect(cel.evaluate("size(note.title) + limit", scope, { note, limit: 2 })).toBe(6);
    expect(cel.evaluate('note.title.matches("\\\\S")', scope, { note: { ...note, title: "   " }, limit: 1 })).toBe(false);
    expect(cel.evaluate('note.status == "saved" ? [note.id] : []', scope, { note, limit: 1 })).toEqual(["n1"]);
  });

  it("checks that a value has the shape of its type", () => {
    expect(cel.conforms(note, "Note")).toBeUndefined();
    expect(cel.conforms({ ...note, status: "lost" }, "Note")).toMatch(/status/);
    expect(cel.conforms({ id: "n1", title: "Milk" }, "Note")).toMatch(/body|status/);
    expect(cel.conforms([note], "list<Note>")).toBeUndefined();
    expect(cel.conforms("x", "int")).toBeDefined();
  });
});

describe("the linker", () => {
  it("takes a snapshot of what a dependent relies on: the signature without the prose", () => {
    const before = snapshotOf(domain, ["Note", "NoteLifecycle"]);
    expect(before["version"]).toBe("0.1.0");
    expect(JSON.stringify(before)).not.toContain("A short text the user keeps");
    expect(JSON.stringify(before)).toContain("size(note.title) <= 120");
    const root = sampleCopy();
    edit(root, IR("notes.domain"), (d) => (d.types[1].description = "A text."));
    expect(snapshotOf(Workspace.load(root).file("notes.domain")!, ["Note", "NoteLifecycle"])["hash"]).toBe(before["hash"]);
    edit(root, IR("notes.domain"), (d) => (d.types[1].fields[2].type = "int"));
    expect(snapshotOf(Workspace.load(root).file("notes.domain")!, ["Note", "NoteLifecycle"])["hash"]).not.toBe(before["hash"]);
  });

  it("hashes the content of a file, whatever its freeze record says", () => {
    expect(irHash({ ...domain.data, status: "frozen", frozen: { hash: "x" } })).toBe(irHash(domain.data));
    expect(irHash({ ...domain.data, title: "Other" })).not.toBe(irHash(domain.data));
  });
});

describe("the reference interpreter", () => {
  const scenario = (id: string) => structuredClone(feature.data["scenarios"].find((s: any) => s.id === id));

  it("passes every scenario of the sample", () => {
    expect(runScenarios(ws, feature).map((r) => [r.id, r.ok])).toEqual(feature.data["scenarios"].map((s: any) => [s.id, true]));
  });

  it("records the screen, the state, the view-state and the port calls after each step", () => {
    const result = new Interpreter(ws, feature).run(scenario("loadFailsThenRetry"));
    expect(result.records.map((r) => [r.action.kind, r.screen, r.state])).toEqual([["start", "NoteList", "failed"], ["expect", "NoteList", "failed"], ["send", "NoteList", "loaded"], ["expect", "NoteList", "loaded"]]);
    expect(result.records[0]!.calls).toEqual([{ operation: "store.list", args: {}, fails: "Unavailable" }]);
    expect(result.records[0]!.visible).toContain("retry");
    expect(result.records[2]!.viewState).toMatchObject({ notes: [] });
  });

  it("fails a scenario whose expectation does not hold, and says where", () => {
    const wrong = scenario("emptyListSaysSo");
    wrong.steps[0].expect.hidden = ["emptyList"];
    expect(new Interpreter(ws, feature).run(wrong)).toMatchObject({ ok: false, failure: { step: 0, message: expect.stringContaining("emptyList") } });
  });

  it("fails a scenario that scripts a port answer nobody asks for, or lacks one that is asked for", () => {
    const extra = scenario("emptyListSaysSo");
    extra.ports.push({ operation: "store.list", returns: "[]" });
    expect(new Interpreter(ws, feature).run(extra).ok).toBe(false);
    const missing = scenario("emptyListSaysSo");
    missing.ports = [];
    expect(new Interpreter(ws, feature).run(missing).ok).toBe(false);
  });

  it("refuses a note that breaks an invariant of the domain, through the use case", () => {
    const result = new Interpreter(ws, feature).run(scenario("blankTitleIsRejected"));
    expect(result.ok).toBe(true);
    expect(result.records.at(-1)).toMatchObject({ screen: "NoteEdit" });
    expect(result.records.flatMap((r) => r.calls.map((c) => c.operation))).not.toContain("store.save");
  });
});

describe("the strings catalog", () => {
  it("reads a CSV with quotes, commas and line breaks inside a cell", () => {
    expect(parseCsv('key,en\na,"Hello, ""you"""\nb,"two\nlines"\n')).toEqual([["key", "en"], ["a", 'Hello, "you"'], ["b", "two\nlines"]]);
  });

  it("reads a catalog by language and refuses one without a key column", () => {
    const catalog = parseCatalog("key,en,it\nsave,Save,Salva\n");
    expect(typeof catalog).toBe("object");
    expect(typeof parseCatalog("name,en\nsave,Save\n")).toBe("string");
    expect(placeholders("Hello {name}, you have {count} notes")).toEqual(["count", "name"]);
  });
});

describe("timestamps, durations and bytes", () => {
  const cel = new Cel(() => undefined);
  const scope = { at: "timestamp", until: "timestamp", ttl: "duration", key: "bytes", marks: "list<timestamp>", spans: "map<string, duration>" };
  const values = { at: "2026-01-02T03:04:05.250Z", until: "2026-01-02T03:04:10Z", ttl: "90s", key: "AQID", marks: ["2026-01-02T03:04:05Z"], spans: { short: "0.25s" } };

  it("go into an expression from their wire form and come out in it", () => {
    expect(cel.evaluate("at < until", scope, values)).toBe(true);
    expect(cel.evaluate("until - at", scope, values)).toBe("4.75s");
    expect(cel.evaluate("at + ttl", scope, values)).toBe("2026-01-02T03:05:35.250Z");
    expect(cel.evaluate('until + duration("1h")', scope, values)).toBe("2026-01-02T04:04:10Z");
    expect(cel.evaluate('ttl >= duration("1m30s") && ttl - duration("2m") == duration("-30s")', scope, values)).toBe(true);
    expect(cel.evaluate('ttl - duration("2m")', scope, values)).toBe("-30s");
    expect(cel.evaluate("size(key)", scope, values)).toBe(3);
    expect(cel.evaluate("key", scope, values)).toBe("AQID");
    expect(cel.evaluate("marks[0] < at && spans.short < ttl", scope, values)).toBe(true);
    expect(cel.check("at + ttl", scope)).toMatchObject({ ok: true });
    expect(cel.check("at + key", scope)).toMatchObject({ ok: false });
  });

  it("a value that is not in the wire form is refused with the reason", () => {
    expect(cel.conforms("2026-01-02T03:04:05Z", "timestamp")).toBeUndefined();
    expect(cel.conforms("2026-01-02 03:04:05", "timestamp")).toMatch(/is not a timestamp as it is written on the wire/);
    expect(cel.conforms("2026-01-02T03:04:05+01:00", "timestamp")).toMatch(/is not a timestamp/);
    expect(cel.conforms("2026-13-41T03:04:05Z", "timestamp")).toMatch(/is not a date that exists/);
    expect(cel.conforms("0.25s", "duration")).toBeUndefined();
    expect(cel.conforms("1h", "duration")).toMatch(/is not a duration as it is written on the wire \(90s\)/);
    expect(cel.conforms("AQID", "bytes")).toBeUndefined();
    expect(cel.conforms("not base64!", "bytes")).toMatch(/is not a bytes/);
    expect(cel.conforms(["2026-01-02T03:04:05Z", 5], "list<timestamp>")).toMatch(/\[1\] is not a timestamp/);
  });
});

describe("regular expressions (0059)", () => {
  const cel = new Cel(() => undefined);
  const scope = { t: "string" };
  const blank = (t: string) => cel.evaluate("!t.matches('\\\\S')", scope, { t });

  it("read \\s as Unicode White_Space, as ICU on iOS and \\p{IsWhite_Space} on Android do", () => {
    for (const space of ["\t", "\u000b", "\u0085", " ", " ", " ", "　"]) expect(blank(space)).toBe(true);
    for (const other of ["​", "﻿", "a"]) expect(blank(other)).toBe(false);
  });

  it("leave a .matches( inside a string literal alone, and name matches in an error", () => {
    expect(cel.evaluate("t == '.matches(x)'", scope, { t: ".matches(x)" })).toBe(true);
    expect(cel.check("t.matches(1)", scope)).toMatchObject({ ok: false });
    expect((cel.check("t.matches(1)", scope) as { message: string }).message).not.toContain("matchesUnicode");
  });
});
