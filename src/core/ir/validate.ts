import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020, type ErrorObject, type ValidateFunction } from "ajv/dist/2020.js";
import type { Diagnostic } from "../diagnostics.js";
import { SourceDocument, pointerToPath } from "./document.js";

export const IR_KINDS = ["domain", "feature", "port", "composition"] as const;
export type IrKind = (typeof IR_KINDS)[number];

/** The folder of the engine's own files (schemas, profiles), found from this module. */
export const ENGINE_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const SCHEMA_DIR = join(ENGINE_ROOT, "schemas");

const compiled = new Map<string, ValidateFunction>();
let ajv: Ajv2020 | undefined;

function readSchema(name: string): object {
  return JSON.parse(readFileSync(join(SCHEMA_DIR, name), "utf8")) as object;
}

/** The validator of a schema under `schemas/`, compiled once. */
export function schemaValidator(name: string): ValidateFunction {
  const known = compiled.get(name);
  if (known) return known;
  if (!ajv) {
    // An unknown keyword in a schema is a fault of the schema. The rules on `type`
    // and `required` are off because the schemas compose elements with `allOf`.
    ajv = new Ajv2020({ allErrors: true, strict: true, strictTypes: false, strictRequired: false, validateFormats: false });
    ajv.addSchema(readSchema("ir/common.schema.json"));
  }
  const validate = ajv.compile(readSchema(name));
  compiled.set(name, validate);
  return validate;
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

/** Checks a parsed document against a schema under `schemas/`. */
export function validateAgainst(source: SourceDocument, schema: string): Diagnostic[] {
  if (source.syntax.length > 0) return [...source.syntax];
  const validate = schemaValidator(schema);
  if (validate(source.data)) return [];
  const diagnostics: Diagnostic[] = [];
  const seen = new Set<string>();
  for (const error of validate.errors ?? []) {
    if (COMPOSITE.has(error.keyword)) continue;
    const message = describe(error);
    const key = `${error.instancePath}|${message}`;
    if (seen.has(key)) continue;
    seen.add(key);
    diagnostics.push(source.finding(pointerToPath(error.instancePath), `schema/${error.keyword.replace(/ /g, "-")}`, message));
  }
  return diagnostics;
}

/** Checks one IR file against the JSON Schema of its kind. */
export function validateIr(source: SourceDocument): Diagnostic[] {
  if (source.syntax.length > 0) return [...source.syntax];
  const kind = source.data["kind"];
  if (typeof kind !== "string" || !(IR_KINDS as readonly string[]).includes(kind)) {
    return [source.finding(["kind"], "schema/kind", `"kind" must be one of ${IR_KINDS.join(", ")}`)];
  }
  return validateAgainst(source, `ir/${kind}.schema.json`);
}

export function validateIrText(text: string, file: string): Diagnostic[] {
  return validateIr(new SourceDocument(file, text));
}

export function validateIrFile(file: string): Diagnostic[] {
  return validateIrText(readFileSync(file, "utf8"), file);
}
