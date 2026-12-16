import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { Cel } from "../src/core/cel/cel.js";
import { realExec } from "../src/core/generate/adapter.js";
import { SourceDocument } from "../src/core/ir/document.js";
import { validateIrText } from "../src/core/ir/validate.js";
import { CEL_TEXTS, FS_TEXTS, engineMessage, schemaText } from "../src/core/messages.js";

// S7-R0-05 (0191): no text a person or a prompt reads comes from a library or from Node.
describe("engine-owned messages (S7-R0-05)", () => {
  const cel = new Cel(() => undefined);
  const scope = { n: "int", s: "string", l: "list<int>" };

  it("CEL: the check and the evaluation say what is wrong in the engine's words", () => {
    const check = (e: string) => {
      const r = cel.check(e, scope);
      return r.ok ? r.type : r.message;
    };
    expect(check("n +")).toBe("the expression is not valid CEL syntax");
    expect(check("x")).toBe("the name x is not in scope");
    expect(check("n + s")).toBe("no operator or function applies to int + string");
    expect(check("size(n)")).toBe("no operator or function applies to size(int)");
    expect(check('l["a"]')).toBe("a list index must be an int, not string");
    expect(check("n.f")).toBe("a value of type int has no fields");
    expect(check("1 ? 2 : 3")).toBe("a condition must be a bool, not int");
    expect(check("'abc")).toBe("the expression has a string that is not closed");
    const evaluate = (e: string) => {
      try {
        cel.evaluate(e, scope, { n: 1, s: "a", l: [1] });
        return "ok";
      } catch (error) {
        return (error as Error).message;
      }
    };
    expect(evaluate("n / 0")).toBe("division by zero");
    expect(evaluate("l[5]")).toBe("the index 5 is out of bounds of a list of 1");
    expect(evaluate("s.matches('[')")).toBe("the regular expression [ is not valid");
    expect(evaluate("int('x')")).toBe("int() cannot convert the value");
  });

  it("schemas: every keyword the engine's schemas use has the engine's text", () => {
    const at = (keyword: string, params: Record<string, unknown>) => schemaText({ keyword, instancePath: "/a", params });
    expect(at("type", { type: "string" })).toBe("/a must be a string");
    expect(at("type", { type: "integer" })).toBe("/a must be an integer");
    expect(at("minLength", { limit: 1 })).toBe("/a must have at least 1 character");
    expect(at("maxLength", { limit: 80 })).toBe("/a must have at most 80 characters");
    expect(at("pattern", { pattern: "^[a-z]+$" })).toBe("/a does not match the pattern ^[a-z]+$");
    expect(at("minimum", { limit: 0 })).toBe("/a must be at least 0");
    expect(at("exclusiveMinimum", { limit: 0 })).toBe("/a must be more than 0");
    expect(at("minItems", { limit: 2 })).toBe("/a must have at least 2 items");
    expect(at("uniqueItems", { i: 0, j: 1 })).toBe("/a has the same item twice, at 1 and 0");
    expect(at("minProperties", { limit: 1 })).toBe("/a must have at least 1 property");
    expect(at("propertyNames", { propertyName: "B" })).toBe('/a has the property "B", whose name is not valid');
    expect(at("oneOf", {})).toBe("/a must match exactly one of its forms");
    expect(at("format", { format: "date" })).toBe("/a is not a valid date");
    // Through the validator itself.
    const found = validateIrText("kind: domain\nid: 3\n", "bad.yaml").map((d) => d.message);
    expect(found.join("; ")).not.toMatch(/must NOT|must match pattern|must be string/);
  });

  it("YAML: the parser's codes are four engine rules with the engine's text", () => {
    const rule = (text: string) => new SourceDocument("x.yaml", text).syntax.map((d) => [d.ruleId, d.message]);
    expect(rule("a: 1\na: 2\n")[0]).toEqual(["yaml/duplicate-key", "a key appears twice in the same map"]);
    expect(rule("a: 1\n---\nb: 2\n")[0]).toEqual(["yaml/multiple-documents", "the file holds more than one YAML document"]);
    expect(rule("a: b: c\n")[0]).toEqual(["yaml/syntax", "this is not valid YAML"]);
    expect(rule("a:\n\t- 1\n").map((r) => r[0])).toContain("yaml/indentation");
  });

  it("Node: a file that does not exist, a JSON text that does not parse, a program that does not start", async () => {
    let missing: unknown;
    try {
      readFileSync("/nowhere/at/all.yaml", "utf8");
    } catch (error) {
      missing = error;
    }
    expect(engineMessage(missing)).toBe("/nowhere/at/all.yaml does not exist");
    let json: unknown;
    try {
      JSON.parse("{nope");
    } catch (error) {
      json = error;
    }
    expect(engineMessage(json)).toBe("the text is not valid JSON");
    expect(engineMessage(new Error("the engine's own words"))).toBe("the engine's own words");
    const ran = await realExec("/no/such/program", [], { cwd: "/", timeoutMs: 5000 });
    expect(ran.output).toBe("/no/such/program could not start (not found)");
  });

  it("no message table holds a library's wording", () => {
    const tables = [...Object.values(CEL_TEXTS), ...Object.values(FS_TEXTS)].join("\n");
    const own = readFileSync("src/core/messages.ts", "utf8");
    for (const library of ["Unknown variable", "no such overload", "found no matching overload", "Unexpected token", "must NOT", "must match pattern", "ENOENT: no such file", "Map keys must be unique", "Unexpected end of JSON"]) {
      expect(tables).not.toContain(library);
      // The facts are read from the library's text, never shown as it is: it appears only inside a regular expression.
      for (const line of own.split("\n").filter((l) => l.includes(library))) expect(line).toMatch(/\/.*\/,?$|^\s*\w+: \//);
    }
  });
});
