import { LineCounter, isNode, parseDocument, type Document } from "yaml";
import type { Diagnostic, Range, Severity } from "../diagnostics.js";
import type { Obj } from "../util.js";

export type Path = readonly (string | number)[];

const START: Range = { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } };

/** A YAML file, parsed, with the place of every node. */
export class SourceDocument {
  readonly doc: Document;
  readonly data: Obj;
  readonly syntax: Diagnostic[] = [];
  private readonly lines = new LineCounter();

  constructor(
    readonly file: string,
    readonly text: string,
  ) {
    this.doc = parseDocument(text, { lineCounter: this.lines, prettyErrors: false, uniqueKeys: true });
    for (const problem of this.doc.errors) {
      this.syntax.push({
        file,
        range: this.span(problem.pos[0], problem.pos[1]),
        severity: "error",
        ruleId: `yaml/${problem.code.toLowerCase().replace(/_/g, "-")}`,
        message: problem.message,
      });
    }
    const data: unknown = this.syntax.length === 0 ? this.doc.toJS() : {};
    this.data = typeof data === "object" && data !== null && !Array.isArray(data) ? (data as Obj) : {};
  }

  private span(from: number, to: number): Range {
    const a = this.lines.linePos(from);
    const b = this.lines.linePos(to);
    return { start: { line: a.line - 1, character: a.col - 1 }, end: { line: b.line - 1, character: b.col - 1 } };
  }

  /** The range of the deepest node that exists on the path: a missing property is reported on its parent. */
  rangeAt(path: Path): Range {
    for (let depth = path.length; depth >= 0; depth--) {
      const node = depth === 0 ? this.doc.contents : this.doc.getIn(path.slice(0, depth), true);
      if (isNode(node) && node.range) return this.span(node.range[0], node.range[1]);
    }
    return START;
  }

  finding(path: Path, ruleId: string, message: string, severity: Severity = "error"): Diagnostic {
    return { file: this.file, range: this.rangeAt(path), severity, ruleId, message };
  }
}

export function pointerToPath(pointer: string): (string | number)[] {
  if (pointer === "") return [];
  return pointer
    .slice(1)
    .split("/")
    .map((part) => part.replace(/~1/g, "/").replace(/~0/g, "~"))
    .map((part) => (/^(0|[1-9][0-9]*)$/.test(part) ? Number(part) : part));
}
