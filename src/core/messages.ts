/**
 * Messages the engine owns (S7-R0-05, 0191). A text a person or a prompt reads never comes from a library or from Node: a
 * library's error is mapped from its code to the engine's wording here, with only the facts of the case (a name, a type, a
 * value) taken from it. The Rust engine maps its libraries' errors to the same texts.
 */

/** What a CEL expression's check or evaluation says, by the library's error code. */
export const CEL_TEXTS: Record<string, string> = {
  // Syntax: the parser's position wording differs between libraries, so it is not repeated.
  unexpected_token: "the expression is not valid CEL syntax",
  unexpected_character: "the expression is not valid CEL syntax",
  unterminated_string: "the expression has a string that is not closed",
  unterminated_triple_quoted_string: "the expression has a string that is not closed",
  newline_in_string: "the expression has a line break inside a string",
  invalid_number: "the expression has a number that is not valid",
  invalid_exponent: "the expression has a number that is not valid",
  reserved_identifier: "the expression uses a reserved word as a name",
  // Types.
  unknown_variable: "the name {0} is not in scope",
  no_such_overload: "no operator or function applies to {0}",
  no_matching_overload: "no operator or function applies to {0}",
  invalid_index_type: "a list index must be an int, not {0}",
  cannot_index_type: "a value of type {0} has no fields",
  invalid_macro_argument: "a macro is given an argument it does not take, such as has() on something that is not a field",
  invalid_condition_type: "a condition must be a bool, not {0}",
  invalid_comparison_type: "these values cannot be compared",
  // Evaluation.
  no_such_key: "the map has no key {0}",
  index_out_of_bounds: "the index {0} is out of bounds of a list of {1}",
  division_by_zero: "division by zero",
  modulo_by_zero: "modulo by zero",
  numeric_overflow: "an integer overflows",
  int_conversion_error: "int() cannot convert the value",
  uint_conversion_error: "uint() cannot convert the value",
  invalid_regular_expression: "the regular expression {0} is not valid",
  invalid_timestamp: "timestamp() takes a date and time in RFC 3339",
  invalid_duration: "duration() cannot read {0}",
};

/** The facts a library's message carries, for the code's text: each capture group is one `{n}`. */
const CEL_FACTS: Record<string, RegExp> = {
  unknown_variable: /Unknown variable: (\S+)/,
  no_such_overload: /no such overload: (.+)$/,
  no_matching_overload: /found no matching overload for '(.+)'$/,
  invalid_index_type: /got '(.+)'$/,
  cannot_index_type: /Cannot index type '(.+)'$/,
  invalid_condition_type: /got '(.+)'$/,
  no_such_key: /^No such key: (?!index out of bounds)(.+)$/,
  index_out_of_bounds: /index (\d+) >= size (\d+)/,
  invalid_regular_expression: /Invalid regular expression: (.*)$/,
  invalid_duration: /Invalid duration string: (.*)$/,
};

export const CEL_CHECK_FALLBACK = "the expression is not valid CEL";
export const CEL_EVAL_FALLBACK = "the expression could not be evaluated";

/** The engine's text for a CEL library error. */
export function celText(error: unknown, stage: "check" | "evaluate"): string {
  const code = typeof error === "object" && error !== null ? (error as { code?: unknown }).code : undefined;
  const message = (error instanceof Error ? error.message : String(error)).split("\n")[0] ?? "";
  const text = typeof code === "string" ? CEL_TEXTS[code] : undefined;
  if (!text) return stage === "check" ? CEL_CHECK_FALLBACK : CEL_EVAL_FALLBACK;
  const facts = CEL_FACTS[code as string]?.exec(message)?.slice(1) ?? [];
  // A fact the library did not give leaves the text without it rather than with a hole.
  if (/\{\d\}/.test(text) && facts.length === 0) return stage === "check" ? CEL_CHECK_FALLBACK : CEL_EVAL_FALLBACK;
  return text.replace(/\{(\d)\}/g, (_, i: string) => (facts[Number(i)] ?? "").replaceAll("matchesUnicode", "matches"));
}

/** A JSON Schema error, as the validator reports it: the keyword that failed, where, and its parameters. */
export interface SchemaError {
  keyword: string;
  instancePath: string;
  params: Record<string, unknown>;
}

const plural = (n: unknown, word: string): string => `${String(n)} ${word}${n === 1 ? "" : "s"}`;
const article = (type: string): string => (/^[aeiou]/.test(type) ? `an ${type}` : `a ${type}`);

/**
 * The engine's text for a schema error (S7-R0-05): every keyword the engine's schemas use has its own wording, and none is
 * the validator's. `where` is the place, `the file` at the root.
 */
export function schemaText(error: SchemaError, root = "the file"): string {
  const where = error.instancePath === "" ? root : error.instancePath;
  const p = error.params;
  switch (error.keyword) {
    case "required":
      return `${where} lacks the property "${String(p["missingProperty"])}"`;
    case "unevaluatedProperties":
      return `${where} has the property "${String(p["unevaluatedProperty"])}", which the schema does not know`;
    case "additionalProperties":
      return `${where} has the property "${String(p["additionalProperty"])}", which the schema does not know`;
    case "enum":
      return `${where} must be one of ${JSON.stringify(p["allowedValues"])}`;
    case "const":
      return `${where} must be ${JSON.stringify(p["allowedValue"])}`;
    case "false schema":
      return `${where} is not allowed here`;
    case "type": {
      const types = Array.isArray(p["type"]) ? (p["type"] as string[]) : String(p["type"]).split(",");
      return `${where} must be ${types.map(article).join(" or ")}`;
    }
    case "minLength":
      return `${where} must have at least ${plural(p["limit"], "character")}`;
    case "maxLength":
      return `${where} must have at most ${plural(p["limit"], "character")}`;
    case "pattern":
      return `${where} does not match the pattern ${String(p["pattern"])}`;
    case "format":
      return `${where} is not a valid ${String(p["format"])}`;
    case "minimum":
      return `${where} must be at least ${String(p["limit"])}`;
    case "maximum":
      return `${where} must be at most ${String(p["limit"])}`;
    case "exclusiveMinimum":
      return `${where} must be more than ${String(p["limit"])}`;
    case "exclusiveMaximum":
      return `${where} must be less than ${String(p["limit"])}`;
    case "minItems":
      return `${where} must have at least ${plural(p["limit"], "item")}`;
    case "maxItems":
      return `${where} must have at most ${plural(p["limit"], "item")}`;
    case "uniqueItems":
      return `${where} has the same item twice, at ${String(p["j"])} and ${String(p["i"])}`;
    case "minProperties":
      return `${where} must have at least ${plural(p["limit"], "property")}`.replace("propertys", "properties");
    case "maxProperties":
      return `${where} must have at most ${plural(p["limit"], "property")}`.replace("propertys", "properties");
    case "propertyNames":
      return `${where} has the property "${String(p["propertyName"])}", whose name is not valid`;
    case "oneOf":
      return `${where} must match exactly one of its forms`;
    case "anyOf":
      return `${where} must match one of its forms`;
    case "not":
      return `${where} has a form it must not have`;
    case "multipleOf":
      return `${where} must be a multiple of ${String(p["multipleOf"])}`;
    case "dependentRequired":
      return `${where} lacks the property "${String(p["missingProperty"])}", which "${String(p["property"])}" needs`;
    default:
      return `${where} is not valid (${error.keyword})`;
  }
}

/** Several schema errors in one line. */
export function schemaTexts(errors: readonly SchemaError[] | null | undefined, root?: string): string {
  return (errors ?? []).filter((e) => !["if", "allOf", "anyOf"].includes(e.keyword) || (errors ?? []).length === 1).map((e) => schemaText(e, root)).join("; ");
}

/**
 * A YAML parse error, by the parser's code (S7-R0-05): four engine rules, each with the engine's text. The parser's own
 * codes and messages, which no Rust parser gives, are not shown.
 */
export function yamlProblem(code: string): { ruleId: string; message: string } {
  switch (code) {
    case "DUPLICATE_KEY":
      return { ruleId: "yaml/duplicate-key", message: "a key appears twice in the same map" };
    case "MULTIPLE_DOCS":
      return { ruleId: "yaml/multiple-documents", message: "the file holds more than one YAML document" };
    case "TAB_AS_INDENT":
    case "BAD_INDENT":
      return { ruleId: "yaml/indentation", message: "the indentation is not valid here" };
    default:
      return { ruleId: "yaml/syntax", message: "this is not valid YAML" };
  }
}

/** What a failed operation on a file or folder says, by the system's error code. */
export const FS_TEXTS: Record<string, string> = {
  ENOENT: "{path} does not exist",
  EACCES: "{path} cannot be read or written: permission denied",
  EPERM: "{path} cannot be changed: the operation is not permitted",
  EISDIR: "{path} is a folder, not a file",
  ENOTDIR: "a part of {path} is not a folder",
  EEXIST: "{path} exists already",
  ENOTEMPTY: "the folder {path} is not empty",
  ENOSPC: "there is no space left to write {path}",
  EMFILE: "too many files are open to open {path}",
  EBUSY: "{path} is in use",
};

/**
 * The engine's text for any error (S7-R0-05, 0191). The engine's own errors keep their text. An error of Node or of a library
 * gets the engine's wording, with only the facts of the case: a system error by its code and path, a JSON or YAML text that
 * does not parse, a path into YAML that does not lead into a map or a list.
 */
export function engineMessage(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  const e = error as Error & { code?: unknown; path?: unknown; syscall?: unknown };
  if (typeof e.code === "string" && typeof e.syscall === "string") {
    const text = FS_TEXTS[e.code];
    const path = typeof e.path === "string" ? e.path : "the file";
    return text ? text.replace("{path}", path) : `${path}: the system refused the operation (${e.code})`;
  }
  if (e instanceof SyntaxError && /JSON/.test(e.message)) return "the text is not valid JSON";
  if (e.name.startsWith("YAML") && typeof e.code === "string") return yamlProblem(e.code).message;
  if (/^Expected YAML collection at|Remaining path/.test(e.message)) return "the path does not lead into a map or a list";
  return e.message;
}

/** The text of a program that could not start: a fixed engine prefix and the system's code (N7). */
export function spawnText(program: string, error: unknown): string {
  const code = typeof (error as { code?: unknown })?.code === "string" ? (error as { code: string }).code : "unknown";
  return `${program} could not start (${code === "ENOENT" ? "not found" : code === "EACCES" ? "permission denied" : code})`;
}
