import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseCatalog } from "../assets/csv.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

/**
 * How a packet says things in words: element names from their titles, texts from the catalog, values as a person reads
 * them, and conditions from a small part of CEL. Nothing here prints an IR identifier, a CEL expression or YAML; what
 * cannot be said in words is said to be so, and the packet is marked `unrendered`.
 */
export class Words {
  /** Every element's title, by its ID, in this file and the files it requires (the first one found wins). */
  private readonly titles = new Map<string, string>();
  /** The catalog key a view element shows, by the element's ID. */
  private readonly nodeTexts = new Map<string, string>();
  /** The catalog's texts in its source language, by key. */
  private readonly texts = new Map<string, string>();
  /** Every identifier this packet may meet: they belong in the references, never in the body. */
  readonly ids = new Set<string>();
  /** Conditions that could not be said in words. */
  readonly unrendered: string[] = [];

  constructor(
    ws: Workspace,
    readonly file: IrFile,
  ) {
    const files = [file, ...asArray<Obj>(file.data["requires"]).map((r) => ws.providerOf(file, r)).filter((f): f is IrFile => f !== undefined)];
    for (const f of files) this.collect(f.data);
    this.ids.add(file.id);
    for (const f of files) this.ids.add(f.id);
    for (const r of asArray<Obj>(file.data["requires"])) if (typeof r["as"] === "string") this.ids.add(r["as"]);
    const strings = file.data["strings"] as Obj | undefined;
    const asset = asArray<Obj>(file.data["assets"]).find((a) => a["id"] === strings?.["catalog"]);
    const path = asset ? join(ws.root, asset["path"]) : undefined;
    const catalog = path && existsSync(path) ? parseCatalog(readFileSync(path, "utf8")) : undefined;
    if (catalog && typeof catalog !== "string") {
      const language = (strings?.["language"] as string | undefined) ?? catalog.languages[0]!;
      for (const [key, texts] of catalog.texts) if (texts[language] !== undefined) this.texts.set(key, texts[language]!);
    }
  }

  private collect(value: unknown): void {
    if (Array.isArray(value)) return value.forEach((v) => this.collect(v));
    if (!value || typeof value !== "object") return;
    const o = value as Obj;
    if (typeof o["id"] === "string") {
      this.ids.add(o["id"]);
      if (typeof o["title"] === "string" && !this.titles.has(o["id"])) this.titles.set(o["id"], o["title"]);
      if (typeof o["text"] === "string" && typeof o["kind"] === "string" && !this.nodeTexts.has(o["id"])) this.nodeTexts.set(o["id"], o["text"]);
    }
    for (const [key, v] of Object.entries(o)) if (key !== "scenarios") this.collect(v);
  }

  /** The name of an element as a person reads it: its title, else its ID split into words. */
  name(id: string | undefined): string {
    if (!id) return "something";
    return this.titles.get(id) ?? splitWords(id);
  }

  /** A view element by its name, with the text it shows when it shows one. */
  nodeWords(id: string): string {
    const key = this.nodeTexts.get(id);
    return key ? `${this.name(id).toLowerCase()} (${this.text(key)})` : this.name(id).toLowerCase();
  }

  /** A catalog text, in quotes; a key with no text is named by its words. */
  text(key: string | undefined): string {
    if (!key) return "no text";
    const t = this.texts.get(key);
    // A placeholder is filled by the app; the packet says where something goes, not its name.
    return t !== undefined ? `“${t.replace(/\{[^}]*\}/g, "…")}”` : `the text ${splitWords(key)}`;
  }

  /** A value as a person reads it. */
  value(value: unknown): string {
    if (value === null || value === undefined) return "nothing";
    if (typeof value === "boolean") return value ? "yes" : "no";
    if (typeof value === "number") return String(value);
    if (typeof value === "string") {
      if (value === "") return "an empty text";
      if (this.titles.has(value)) return this.name(value);
      return `“${value.length > 40 ? `${value.slice(0, 37)}…` : value}”`;
    }
    if (Array.isArray(value)) {
      if (value.length === 0) return "none";
      const shown = value.slice(0, 3).map((v) => this.value(v));
      return `${value.length} (${shown.join(", ")}${value.length > 3 ? ", …" : ""})`;
    }
    const o = value as Obj;
    // An entity is named by its title, or its first text field.
    const label = typeof o["title"] === "string" ? o["title"] : Object.values(o).find((v) => typeof v === "string" && v !== "");
    return label !== undefined ? `“${label}”` : "a value";
  }

  /** A condition in words, or a sentence that says it cannot be put in words (and the packet records it). */
  condition(expr: string): string {
    try {
      return this.say(parse(expr));
    } catch {
      this.unrendered.push(expr);
      return "a condition this packet cannot say in words (see the references)";
    }
  }

  private say(node: Node): string {
    switch (node.kind) {
      case "ident":
        if (node.name === "state") return "the state";
        return this.name(node.name);
      case "literal":
        return this.value(node.value);
      case "member":
        return `the ${this.name(node.name).toLowerCase()} of ${this.say(node.object)}`;
      case "not":
        return node.operand.kind === "ident" ? `${this.name(node.operand.name)} does not hold` : `it is not so that ${this.say(node.operand)}`;
      case "call": {
        if (node.name === "size" && node.args.length === 1) return `the number of ${this.say(node.args[0]!).replace(/^the /, "")}`;
        throw new Error("unknown call");
      }
      case "binary": {
        const { op, left, right } = node;
        if (op === "&&") return `${this.say(left)} and ${this.say(right)}`;
        if (op === "||") return `${this.say(left)} or ${this.say(right)}`;
        if (left.kind === "ident" && left.name === "state" && right.kind === "literal" && typeof right.value === "string") {
          return op === "==" ? `it is ${this.name(right.value)}` : op === "!=" ? `it is not ${this.name(right.value)}` : thrown();
        }
        const words: Record<string, string> = { "==": "is", "!=": "is not", "<": "is less than", "<=": "is at most", ">": "is more than", ">=": "is at least" };
        if (!(op in words)) throw new Error("unknown operator");
        return `${this.say(left)} ${words[op]} ${this.say(right)}`;
      }
    }
  }
}

function thrown(): never {
  throw new Error("cannot say");
}

/** `retryTapped` → "retry tapped"; `NoteList` → "note list"; `load_failed` → "load failed". */
export function splitWords(id: string): string {
  return id
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Za-z])(\d)/g, "$1 $2")
    .replace(/[_.-]+/g, " ")
    .toLowerCase();
}

type Node =
  | { kind: "ident"; name: string }
  | { kind: "literal"; value: unknown }
  | { kind: "member"; object: Node; name: string }
  | { kind: "not"; operand: Node }
  | { kind: "call"; name: string; args: Node[] }
  | { kind: "binary"; op: string; left: Node; right: Node };

/** A parser for the part of CEL a packet says in words: names, literals, fields, `!`, comparisons, `&&`, `||`, `size()`. */
function parse(expr: string): Node {
  const tokens = [...expr.matchAll(/\s*(?:("(?:[^"\\]|\\.)*")|(\d+(?:\.\d+)?)|(&&|\|\||==|!=|<=|>=|[<>!().,])|([A-Za-z_]\w*))/gy)];
  if (tokens.map((t) => t[0]).join("").trim() !== expr.trim()) throw new Error("cannot read");
  const list = tokens.map((t) => t[1] ?? t[2] ?? t[3] ?? t[4]!);
  let at = 0;
  const peek = () => list[at];
  const next = () => list[at++];
  const expect = (t: string) => {
    if (next() !== t) throw new Error(`expected ${t}`);
  };
  const prec: Record<string, number> = { "||": 1, "&&": 2, "==": 3, "!=": 3, "<": 4, "<=": 4, ">": 4, ">=": 4 };
  const primary = (): Node => {
    const t = next();
    if (t === undefined) throw new Error("end");
    if (t === "!") return { kind: "not", operand: postfix(primary()) };
    if (t === "(") {
      const inner = binary(0);
      expect(")");
      return inner;
    }
    if (t.startsWith('"')) return { kind: "literal", value: JSON.parse(t) };
    if (/^\d/.test(t)) return { kind: "literal", value: Number(t) };
    if (t === "true" || t === "false") return { kind: "literal", value: t === "true" };
    if (t === "null") return { kind: "literal", value: null };
    if (/^[A-Za-z_]/.test(t)) {
      if (peek() === "(") {
        next();
        const args: Node[] = [];
        while (peek() !== ")") {
          args.push(binary(0));
          if (peek() === ",") next();
        }
        expect(")");
        return { kind: "call", name: t, args };
      }
      return { kind: "ident", name: t };
    }
    throw new Error(`cannot read ${t}`);
  };
  const postfix = (node: Node): Node => {
    while (peek() === ".") {
      next();
      const name = next()!;
      if (peek() === "(") throw new Error("method");
      node = { kind: "member", object: node, name };
    }
    return node;
  };
  const binary = (min: number): Node => {
    let left = postfix(primary());
    while (peek() !== undefined && prec[peek()!] !== undefined && prec[peek()!]! > min) {
      const op = next()!;
      left = { kind: "binary", op, left, right: binary(prec[op]!) };
    }
    return left;
  };
  const tree = binary(0);
  if (at !== list.length) throw new Error("left over");
  return tree;
}
