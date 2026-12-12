import { REFERENCES, isIdentifierShaped } from "./behavior.js";

export interface LanguageProblem {
  line: number;
  what: "yaml" | "cel" | "path" | "identifier";
  text: string;
}

/**
 * `packet/language` (R1): the body of a packet, everything before its references, is in words. It refuses YAML syntax,
 * CEL expressions, dotted paths and identifiers of the IR. An identifier is refused when it is one of the IR's IDs and
 * has the shape of one (a capital inside it, a digit, an underscore or a hyphen): an ID that is a plain word, such as
 * `notes` or `retry`, cannot be told from the word, and is allowed.
 */
export function lintPacket(text: string, ids: Iterable<string>): LanguageProblem[] {
  const known = new Set([...ids].filter(isIdentifierShaped));
  const end = text.indexOf(`\n${REFERENCES}`);
  const body = end >= 0 ? text.slice(0, end) : text;
  const problems: LanguageProblem[] = [];
  body.split("\n").forEach((raw, i) => {
    const line = i + 1;
    // Quoted catalog texts are what the app shows: they are read as they are.
    const lineText = raw.replace(/“[^”]*”/g, "“…”");
    const add = (what: LanguageProblem["what"], found: string) => problems.push({ line, what, text: found });
    const yaml = /^\s*(?:-\s+)?[A-Za-z_][\w-]*:\s+\S/.exec(lineText) ?? /\{\s*[A-Za-z_][\w-]*:\s/.exec(lineText) ?? /\[[^\]]*,[^\]]*\]/.exec(lineText);
    if (yaml && !/^\s*(?:-\s+)?\*\*/.test(lineText)) add("yaml", lineText.trim());
    const cel = /==|!=|&&|\|\||<=|>=|\bsize\(|![A-Za-z(]|\b\w+\.(?:all|exists|filter|map)\(/.exec(lineText);
    if (cel) add("cel", cel[0]);
    const path = /\b[A-Za-z_][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*\b/.exec(lineText);
    if (path) add("path", path[0]);
    for (const token of lineText.match(/\b[A-Za-z_][A-Za-z0-9_-]*\b/g) ?? []) if (known.has(token)) add("identifier", token);
  });
  return problems;
}
