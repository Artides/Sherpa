import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { reference } from "../scripts/schema-reference.js";
import { REPO } from "./support/stand-in.js";

describe("the documents made from the sources", () => {
  it("the IR schema reference is what the script writes from the schema files", () => {
    // After a change of schemas/ir: npx tsx scripts/schema-reference.ts
    expect(readFileSync(join(REPO, "docs", "ir-reference.md"), "utf8")).toBe(reference());
  });

  it("the reference has every definition of every IR schema, and every link in it lands", () => {
    const page = reference();
    for (const name of ["common", "domain", "port", "feature", "composition"]) {
      const schema = JSON.parse(readFileSync(join(REPO, "schemas", "ir", `${name}.schema.json`), "utf8"));
      for (const def of Object.keys(schema.$defs ?? {})) expect(page).toContain(`<a id="${`${name}-${def}`.toLowerCase()}"></a>${def}`);
    }
    const anchors = new Set([...page.matchAll(/<a id="([^"]+)">/g)].map((m) => m[1]));
    const links = [...page.matchAll(/\]\(#([^)]+)\)/g)].map((m) => m[1]!);
    expect(links.length).toBeGreaterThan(80);
    expect(links.filter((l) => !anchors.has(l))).toEqual([]);
  });

  it("the README links the reference and names every command of the CLI", () => {
    const readme = readFileSync(join(REPO, "README.md"), "utf8");
    expect(readme).toContain("(docs/ir-reference.md)");
    expect(readme).toContain("(docs/packs.md)");
    const usage = /const USAGE = `([\s\S]*?)`;/.exec(readFileSync(join(REPO, "src/cli/main.ts"), "utf8"))![1]!;
    const commands = new Set(usage.split("\n").filter((l) => /^ {2}[a-z]/.test(l)).map((l) => l.trim().split(" ")[0]!));
    expect([...commands].filter((c) => !new RegExp(`sherpa ${c}\\b`).test(readme))).toEqual([]);
  });
});
