import { Environment } from "@marcbachmann/cel-js";
import { parseType, showType, type TypeExpr, type TypeResolver } from "../ir/types.js";

/** The variables an expression may read: name to IR type reference. */
export type Scope = Record<string, string>;

export type CheckResult = { ok: true; type: string } | { ok: false; message: string };

export class CelError extends Error {}

type Declaration = string | { schema: Record<string, string> };

/**
 * How the three wire types are written in JSON, in an IR, a vector and on every target:
 * a timestamp as RFC 3339 in UTC with at most milliseconds (`2026-01-02T03:04:05.250Z`), a duration as seconds
 * with an `s` (`90s`, `0.25s`, `-3.5s`), bytes as base64 with padding.
 */
export const WIRE = {
  timestamp: /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,3})?Z$/,
  duration: /^-?\d+(\.\d{1,9})?s$/,
  bytes: /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/,
} as const;

/** Says why a string is not the wire form of the type, or nothing when it is. */
export function wireProblem(name: "timestamp" | "duration" | "bytes", value: string): string | undefined {
  if (!WIRE[name].test(value)) return `is not a ${name} as it is written on the wire (${name === "timestamp" ? "2026-01-02T03:04:05Z" : name === "duration" ? "90s" : "base64"})`;
  if (name === "timestamp" && Number.isNaN(new Date(value).getTime())) return "is not a date that exists";
  return undefined;
}

const durations = new Environment().registerVariable("s", "string");

function wireToCel(name: string, value: unknown): unknown {
  if (typeof value !== "string") return value;
  if (name === "timestamp") return new Date(value);
  if (name === "duration") return durations.evaluate("duration(s)", { s: value });
  if (name === "bytes") return new Uint8Array(Buffer.from(value, "base64"));
  return value;
}

/** A duration literal of CEL (`"1h30m"`, `"90s"`) moved by some milliseconds, in the wire form. */
export function durationNear(literal: string, ms: number): string {
  return fromCel(durations.evaluate(`duration(s) + duration("${ms / 1000}s")`, { s: literal })) as string;
}

function isDuration(value: object): value is { seconds: bigint; nanos: number } {
  return value.constructor?.name === "Duration" && typeof (value as { seconds?: unknown }).seconds === "bigint";
}

/** A duration of the library as seconds with an `s`, exact to the nanosecond. */
function durationText(value: { seconds: bigint; nanos: number }): string {
  const total = value.seconds * 1_000_000_000n + BigInt(value.nanos);
  const abs = total < 0n ? -total : total;
  const fraction = (abs % 1_000_000_000n).toString().padStart(9, "0").replace(/0+$/, "");
  return `${total < 0n ? "-" : ""}${abs / 1_000_000_000n}${fraction ? `.${fraction}` : ""}s`;
}

function firstLine(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  return (text.split("\n")[0] ?? text).replaceAll("matchesUnicode", "matches");
}

/**
 * CEL for the IR. The library type-checks and evaluates; this class declares IR types to it,
 * converts values at the boundary and checks values against IR types.
 *
 * An entity or value is a CEL map; an enum value is a string. The library checks field names on a
 * variable of an entity type; inside lists it sees `dyn`, so `conforms` checks values at run time.
 */
export class Cel {
  private readonly environments = new Map<string, Environment>();

  constructor(private readonly resolve: TypeResolver) {}

  private scalar(type: TypeExpr): string {
    switch (type.kind) {
      case "prim":
        if (type.name === "timestamp") return "google.protobuf.Timestamp";
        if (type.name === "duration") return "google.protobuf.Duration";
        return type.name;
      case "named":
        return this.resolve(type)?.kind === "enum" ? "string" : "map<string, dyn>";
      case "list":
        return `list<${this.scalar(type.item)}>`;
      case "map":
        return `map<${this.scalar(type.key)}, ${this.scalar(type.value)}>`;
      case "unit":
        return "dyn";
    }
  }

  private declaration(ref: string): Declaration {
    const type = parseType(ref);
    if (!type) return "dyn";
    if (type.kind === "named") {
      const def = this.resolve(type);
      if (def && def.kind !== "enum" && def.fields) {
        const schema: Record<string, string> = {};
        for (const field of def.fields) {
          const inner = parseType(field.type);
          schema[field.id] = inner ? new Cel(def.resolve).scalar(inner) : "dyn";
        }
        return { schema };
      }
    }
    return this.scalar(type);
  }

  private environment(scope: Scope): Environment {
    const key = JSON.stringify(Object.entries(scope).sort());
    const known = this.environments.get(key);
    if (known) return known;
    const env = new Environment({ unlistedVariablesAreDyn: false, homogeneousAggregateLiterals: false, enableOptionalTypes: false });
    env.registerFunction("string.matchesUnicode(string): bool", (text: string, pattern: string) => unicodeRegExp(pattern).test(text));
    for (const [name, ref] of Object.entries(scope)) {
      const declaration = this.declaration(ref);
      if (typeof declaration === "string") env.registerVariable(name, declaration);
      else env.registerVariable(name, declaration);
    }
    this.environments.set(key, env);
    return env;
  }

  /** Type-checks an expression. */
  check(expr: string, scope: Scope): CheckResult {
    try {
      const result = this.environment(scope).check(unicodeMatches(expr)) as { valid: boolean; type?: unknown; error?: unknown };
      if (result.valid) return { ok: true, type: String(result.type) };
      return { ok: false, message: firstLine(result.error) };
    } catch (error) {
      return { ok: false, message: firstLine(error) };
    }
  }

  /** Type-checks an expression and compares its type with the one expected. Returns what is wrong, if anything. */
  expects(expr: string, scope: Scope, expected: string): string | undefined {
    const result = this.check(expr, scope);
    if (!result.ok) return result.message;
    const type = parseType(expected);
    if (!type) return `unknown type ${expected}`;
    return this.compatible(result.type, type) ? undefined : `has type ${result.type}, expected ${expected}`;
  }

  private compatible(actual: string, expected: TypeExpr): boolean {
    if (actual === "dyn" || expected.kind === "unit") return true;
    switch (expected.kind) {
      case "prim":
        return actual === this.scalar(expected);
      case "named": {
        const def = this.resolve(expected);
        if (def?.kind === "enum") return actual === "string";
        // A map literal, or the type the library made for a declared entity.
        return !["string", "int", "uint", "double", "bool", "bytes"].includes(actual) && !actual.startsWith("list<");
      }
      case "list": {
        const inner = /^list<(.+)>$/.exec(actual);
        if (!inner) return false;
        return inner[1] === "T" || this.compatible(inner[1]!, expected.item);
      }
      case "map":
        return actual.startsWith("map<");
    }
  }

  /** Evaluates an expression. Values go in and come out as JSON values. */
  evaluate(expr: string, scope: Scope, values: Record<string, unknown>): unknown {
    const context: Record<string, unknown> = {};
    for (const [name, ref] of Object.entries(scope)) {
      if (!(name in values)) throw new CelError(`no value for ${name}`);
      const type = parseType(ref);
      context[name] = type ? this.toCel(values[name], type) : values[name];
    }
    try {
      return fromCel(this.environment(scope).evaluate(unicodeMatches(expr), context));
    } catch (error) {
      throw new CelError(firstLine(error));
    }
  }

  private toCel(value: unknown, type: TypeExpr): unknown {
    switch (type.kind) {
      case "prim":
        if (type.name === "timestamp" || type.name === "duration" || type.name === "bytes") return wireToCel(type.name, value);
        return type.name === "int" && typeof value === "number" && Number.isInteger(value) ? BigInt(value) : value;
      case "list":
        return Array.isArray(value) ? value.map((item) => this.toCel(item, type.item)) : value;
      case "map":
        return typeof value === "object" && value !== null && !Array.isArray(value) ? Object.fromEntries(Object.entries(value).map(([k, item]) => [k, this.toCel(item, type.value)])) : value;
      case "named": {
        const def = this.resolve(type);
        if (!def?.fields || typeof value !== "object" || value === null) return value;
        const out: Record<string, unknown> = { ...(value as Record<string, unknown>) };
        const inner = new Cel(def.resolve);
        for (const field of def.fields) {
          const fieldType = parseType(field.type);
          if (fieldType && field.id in out) out[field.id] = inner.toCel(out[field.id], fieldType);
        }
        return out;
      }
      default:
        return value;
    }
  }

  /** Says why a JSON value is not a value of the type, or nothing when it is. */
  conforms(value: unknown, ref: string): string | undefined {
    const type = parseType(ref);
    return type ? this.conformsTo(value, type, "") : `unknown type ${ref}`;
  }

  private conformsTo(value: unknown, type: TypeExpr, at: string): string | undefined {
    const where = at === "" ? "the value" : at;
    switch (type.kind) {
      case "unit":
        return undefined;
      case "prim":
        switch (type.name) {
          case "string":
            return typeof value === "string" ? undefined : `${where} is not a string`;
          case "bytes":
          case "timestamp":
          case "duration": {
            if (typeof value !== "string") return `${where} is not a ${type.name}`;
            const problem = wireProblem(type.name, value);
            return problem ? `${where} ${problem}` : undefined;
          }
          case "bool":
            return typeof value === "boolean" ? undefined : `${where} is not a bool`;
          case "int":
            return typeof value === "number" && Number.isInteger(value) ? undefined : `${where} is not an int`;
          case "double":
            return typeof value === "number" ? undefined : `${where} is not a double`;
        }
        return undefined;
      case "list": {
        if (!Array.isArray(value)) return `${where} is not a list`;
        for (let i = 0; i < value.length; i++) {
          const problem = this.conformsTo(value[i], type.item, `${at}[${i}]`);
          if (problem) return problem;
        }
        return undefined;
      }
      case "map": {
        if (typeof value !== "object" || value === null || Array.isArray(value)) return `${where} is not a map`;
        for (const [key, item] of Object.entries(value)) {
          const problem = this.conformsTo(item, type.value, `${at}[${JSON.stringify(key)}]`);
          if (problem) return problem;
        }
        return undefined;
      }
      case "named": {
        const def = this.resolve(type);
        if (!def) return `unknown type ${showType(type)}`;
        if (def.kind === "enum") {
          return typeof value === "string" && (def.values ?? []).some((v) => v.id === value)
            ? undefined
            : `${where} is not a value of ${def.id}: ${JSON.stringify(value)}`;
        }
        if (typeof value !== "object" || value === null || Array.isArray(value)) return `${where} is not a ${def.id}`;
        const fields = def.fields ?? [];
        const record = value as Record<string, unknown>;
        for (const key of Object.keys(record)) {
          if (!fields.some((f) => f.id === key)) return `${where} has the field ${key}, which ${def.id} does not have`;
        }
        const inner = new Cel(def.resolve);
        for (const field of fields) {
          if (!(field.id in record)) return `${where} lacks the field ${field.id} of ${def.id}`;
          const fieldType = parseType(field.type);
          if (!fieldType) return `unknown type ${field.type}`;
          const problem = inner.conformsTo(record[field.id], fieldType, `${at}.${field.id}`.replace(/^\./, ""));
          if (problem) return problem;
        }
        return undefined;
      }
    }
  }
}

/** Turns what the library returns into a JSON value. */
export function fromCel(value: unknown): unknown {
  if (typeof value === "bigint") {
    if (value > BigInt(Number.MAX_SAFE_INTEGER) || value < BigInt(Number.MIN_SAFE_INTEGER)) {
      throw new CelError(`the integer ${value} cannot be written exactly in a vector`);
    }
    return Number(value);
  }
  // Whole seconds are written without a fraction, so that one instant has one spelling.
  if (value instanceof Date) return value.toISOString().replace(".000Z", "Z");
  if (value instanceof Uint8Array) return Buffer.from(value).toString("base64");
  if (value !== null && typeof value === "object" && isDuration(value)) return durationText(value);
  if (Array.isArray(value)) return value.map(fromCel);
  if (value instanceof Map) {
    const out: Record<string, unknown> = {};
    for (const [key, item] of value) out[String(key)] = fromCel(item);
    return out;
  }
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, item] of Object.entries(value)) out[key] = fromCel(item);
    return out;
  }
  return value;
}

/**
 * A CEL regular expression as the targets read it (0059): `\s` is the Unicode White_Space property (U+0085 is white
 * space, U+FEFF and U+200B are not), as in ICU on iOS and `\p{IsWhite_Space}` on Android; JavaScript's own `\s`
 * differs on both. The pattern is read in Unicode mode, so `.` is one code point.
 */
export function unicodeRegExp(pattern: string): RegExp {
  let out = "";
  for (let i = 0; i < pattern.length; i++) {
    const c = pattern[i]!;
    if (c === "\\" && i + 1 < pattern.length) {
      const next = pattern[i + 1]!;
      out += next === "s" ? "\\p{White_Space}" : next === "S" ? "\\P{White_Space}" : c + next;
      i++;
    } else out += c;
  }
  try {
    return new RegExp(out, "u");
  } catch {
    throw new CelError(`Invalid regular expression: ${pattern}`);
  }
}

/** The expression with every call of `.matches(` outside a string literal made a call of the engine's `matchesUnicode`. */
export function unicodeMatches(expr: string): string {
  let out = "";
  let quote: string | null = null;
  for (let i = 0; i < expr.length; i++) {
    const c = expr[i]!;
    if (quote) {
      out += c;
      if (c === "\\") out += expr[++i] ?? "";
      else if (c === quote) quote = null;
    } else if (c === '"' || c === "'") {
      quote = c;
      out += c;
    } else if (expr.startsWith(".matches(", i)) {
      out += ".matchesUnicode(";
      i += ".matches(".length - 1;
    } else out += c;
  }
  return out;
}
