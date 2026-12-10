import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020, type ErrorObject, type ValidateFunction } from "ajv/dist/2020.js";
import { LineCounter, isNode, parseDocument, type Document } from "yaml";
import type { Diagnostic, Range } from "../diagnostics.js";

export const IR_KINDS = ["domain", "feature", "port", "composition"] as const;
export type IrKind = (typeof IR_KINDS)[number];

const SCHEMA_DIR = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "schemas", "ir");

let validators: Map<IrKind, ValidateFunction> | undefined;

function loadValidators(): Map<IrKind, ValidateFunction> {
  if (validators) return validators;
  const read = (name: string): object => JSON.parse(readFileSync(join(SCHEMA_DIR, name), "utf8")) as object;
  // An unknown keyword in a schema is a fault of the schema. The rules on `type`
  // and `required` are off because the schemas compose elements with `allOf`.
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictTypes: false, strictRequired: false, validateFormats: false });
  ajv.addSchema(read("common.schema.json"));
  const compiled = new Map<IrKind, ValidateFunction>();
  for (const kind of IR_KINDS) compiled.set(kind, ajv.compile(read(`${kind}.schema.json`)));
  validators = compiled;
  return compiled;
}

const START: Range = { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } };

function rangeAt(doc: Document, lines: LineCounter, path: readonly (string | number)[]): Range {
  // The deepest node that exists: a missing property is reported on its parent.
  for (let depth = path.length; depth >= 0; depth--) {
    const node = depth === 0 ? doc.contents : doc.getIn(path.slice(0, depth), true);
    if (isNode(node) && node.range) {
      const [from, to] = node.range;
      const a = lines.linePos(from);
      const b = lines.linePos(to);
      return { start: { line: a.line - 1, character: a.col - 1 }, end: { line: b.line - 1, character: b.col - 1 } };
    }
  }
  return START;
}

function pointerToPath(pointer: string): (string | number)[] {
  if (pointer === "") return [];
  return pointer
    .slice(1)
    .split("/")
    .map((part) => part.replace(/~1/g, "/").replace(/~0/g, "~"))
    .map((part) => (/^(0|[1-9][0-9]*)$/.test(part) ? Number(part) : part));
}

function describe(error: ErrorObject): string {
  const where = error.instancePath === "" ? "the file" : error.instancePath;
  switch (error.keyword) {
    case "required":
      return `${where} lacks the property "${String(error.params["missingProperty"])}"`;
    case "unevaluatedProperties":
      return `${where} has the property "${String(error.params["unevaluatedProperty"])}", which the schema does not know`;
    case "additionalProperties":
      return `${where} has the property "${String(error.params["additionalProperty"])}", which the schema does not know`;
    case "enum":
      return `${where} must be one of ${JSON.stringify(error.params["allowedValues"])}`;
    case "const":
      return `${where} must be ${JSON.stringify(error.params["allowedValue"])}`;
    case "false schema":
      return `${where} is not allowed here`;
    default:
      return `${where} ${error.message ?? "is not valid"}`;
  }
}

/** Keywords that only repeat what the errors beneath them already say. */
const COMPOSITE = new Set(["if", "allOf", "anyOf"]);

/**
 * Checks the text of one IR file against the JSON Schema of its kind.
 * Returns no diagnostics when the file is valid.
 */
export function validateIrText(text: string, file: string): Diagnostic[] {
  const lines = new LineCounter();
  const doc = parseDocument(text, { lineCounter: lines, prettyErrors: false, uniqueKeys: true });
  const diagnostics: Diagnostic[] = [];

  for (const problem of doc.errors) {
    const a = lines.linePos(problem.pos[0]);
    const b = lines.linePos(problem.pos[1]);
    diagnostics.push({
      file,
      range: { start: { line: a.line - 1, character: a.col - 1 }, end: { line: b.line - 1, character: b.col - 1 } },
      severity: "error",
      ruleId: `yaml/${problem.code.toLowerCase().replace(/_/g, "-")}`,
      message: problem.message,
    });
  }
  if (diagnostics.length > 0) return diagnostics;

  const data: unknown = doc.toJS();
  const kind = typeof data === "object" && data !== null ? (data as Record<string, unknown>)["kind"] : undefined;
  if (typeof kind !== "string" || !(IR_KINDS as readonly string[]).includes(kind)) {
    return [
      {
        file,
        range: rangeAt(doc, lines, ["kind"]),
        severity: "error",
        ruleId: "schema/kind",
        message: `"kind" must be one of ${IR_KINDS.join(", ")}`,
      },
    ];
  }

  const validate = loadValidators().get(kind as IrKind)!;
  if (validate(data)) return [];

  const seen = new Set<string>();
  for (const error of validate.errors ?? []) {
    if (COMPOSITE.has(error.keyword)) continue;
    const message = describe(error);
    const key = `${error.instancePath}|${message}`;
    if (seen.has(key)) continue;
    seen.add(key);
    diagnostics.push({
      file,
      range: rangeAt(doc, lines, pointerToPath(error.instancePath)),
      severity: "error",
      ruleId: `schema/${error.keyword.replace(/ /g, "-")}`,
      message,
    });
  }
  return diagnostics;
}

export function validateIrFile(file: string): Diagnostic[] {
  return validateIrText(readFileSync(file, "utf8"), file);
}
