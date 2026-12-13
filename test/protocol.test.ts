import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { regenerate } from "../src/server/protocol-doc.js";
import { EVENTS, METHODS, RESERVED } from "../src/server/rpc.js";
import { REPO } from "./support/stand-in.js";

describe("docs/protocol.md", () => {
  const doc = readFileSync(join(REPO, "docs", "protocol.md"), "utf8");

  it("says what the method table says: run `npx tsx scripts/protocol.ts` after changing it", () => {
    expect(regenerate(doc)).toBe(doc);
  });

  it("names every method, event and reserved name, and the README links it", () => {
    for (const name of Object.keys(METHODS)) expect(doc).toContain(`\`${name}\``);
    for (const e of EVENTS) expect(doc).toContain(`\`${e.type}\``);
    for (const name of [...Object.keys(RESERVED.methods), ...Object.keys(RESERVED.events)]) expect(doc).toContain(`\`${name}\``);
    // A reserved name is never also a method: when its milestone lands, it moves from one table to the other.
    expect(Object.keys(RESERVED.methods).filter((m) => m in METHODS)).toEqual([]);
    expect(readFileSync(join(REPO, "README.md"), "utf8")).toContain("(docs/protocol.md)");
  });

  it("every method's parameters are documented, and every example in the document is a method that exists", () => {
    for (const [name, m] of Object.entries(METHODS)) {
      expect(m.doc.length, name).toBeGreaterThan(10);
      for (const p of m.params ?? []) expect(p.doc.length, `${name} ${p.name}`).toBeGreaterThan(2);
    }
    const examples = [...doc.matchAll(/"method": ?"([a-zA-Z0-9.]+)"/g)].map((m) => m[1]!).filter((m) => m !== "event");
    expect(examples.length).toBeGreaterThan(5);
    expect(examples.filter((m) => !(m in METHODS))).toEqual([]);
  });
});
