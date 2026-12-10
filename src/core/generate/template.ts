/**
 * The template language of a pack. Small on purpose: a template spells what a program already decided.
 *
 *   {{path}}                      a value, looked up from the innermost scope outwards
 *   {{#each path sep=", "}}…{{/each}}   once per item; `this` is the item, `@first` and `@last` are flags
 *   {{#if path}}…{{else}}…{{/if}}       when the value is not false, empty or missing
 *   {{#unless path}}…{{/unless}}
 *
 * A tag alone on its line leaves no empty line behind.
 */
type Node = { kind: "text"; text: string } | { kind: "value"; path: string } | { kind: "each"; path: string; sep: string; body: Node[] } | { kind: "if"; path: string; negate: boolean; body: Node[]; otherwise: Node[] };

export class TemplateError extends Error {}

function parse(source: string, name: string): Node[] {
  // A block tag that stands alone on a line takes the line with it.
  const text = source.replace(/^[ \t]*(\{\{[#/][^}]*\}\}|\{\{else\}\})[ \t]*\r?\n/gm, "$1");
  const root: Node[] = [];
  const stack: { node?: Extract<Node, { body: Node[] }>; into: Node[] }[] = [{ into: root }];
  const tag = /\{\{([^}]*)\}\}/g;
  let last = 0;
  for (let m = tag.exec(text); m; m = tag.exec(text)) {
    const top = stack.at(-1)!;
    if (m.index > last) top.into.push({ kind: "text", text: text.slice(last, m.index) });
    last = m.index + m[0].length;
    const body = m[1]!.trim();
    const each = /^#each\s+(\S+)(?:\s+sep="((?:[^"\\]|\\.)*)")?$/.exec(body);
    const cond = /^#(if|unless)\s+(\S+)$/.exec(body);
    if (each) {
      const node: Node = { kind: "each", path: each[1]!, sep: (each[2] ?? "").replace(/\\n/g, "\n").replace(/\\"/g, '"'), body: [] };
      top.into.push(node);
      stack.push({ node, into: node.body });
    } else if (cond) {
      const node: Node = { kind: "if", path: cond[2]!, negate: cond[1] === "unless", body: [], otherwise: [] };
      top.into.push(node);
      stack.push({ node, into: node.body });
    } else if (body === "else") {
      if (top.node?.kind !== "if") throw new TemplateError(`${name}: {{else}} outside {{#if}}`);
      top.into = top.node.otherwise;
    } else if (body.startsWith("/")) {
      const open = stack.pop();
      const expected = open?.node?.kind === "each" ? "each" : open?.node?.negate ? "unless" : "if";
      if (!open?.node || body.slice(1) !== expected) throw new TemplateError(`${name}: {{${body}}} closes nothing`);
    } else if (/^[@A-Za-z_][\w.@]*$/.test(body)) top.into.push({ kind: "value", path: body });
    else throw new TemplateError(`${name}: unknown tag {{${body}}}`);
  }
  if (stack.length > 1) throw new TemplateError(`${name}: a block is not closed`);
  if (last < text.length) root.push({ kind: "text", text: text.slice(last) });
  return root;
}

/**
 * A value to print is looked up from the innermost scope outwards. The subject of a block (`#if`, `#unless`, `#each`)
 * is looked up in the innermost scope only: an item that lacks an optional field must not pick up
 * a field of the same name from what surrounds it. `@root.` names the outermost scope from anywhere.
 */
function lookup(all: readonly unknown[], whole: string, name: string, local = false): unknown {
  const fromRoot = whole.startsWith("@root.");
  const path = fromRoot ? whole.slice(6) : whole;
  const scopes = fromRoot ? all.slice(0, 1) : local && all.length > 1 ? all.slice(-2) : all;
  const [head, ...rest] = path.split(".") as [string, ...string[]];
  let value: unknown;
  let found = false;
  for (let i = scopes.length - 1; i >= 0 && !found; i--) {
    const scope = scopes[i];
    if (head === "this") [value, found] = [scope, true];
    else if (scope !== null && typeof scope === "object" && head in (scope as object)) [value, found] = [(scope as Record<string, unknown>)[head], true];
  }
  if (!found) return undefined;
  for (const key of rest) {
    if (value === null || typeof value !== "object") throw new TemplateError(`${name}: ${path} goes through a value that has no ${key}`);
    value = (value as Record<string, unknown>)[key];
  }
  return value;
}

function truthy(value: unknown): boolean {
  return Array.isArray(value) ? value.length > 0 : value !== undefined && value !== null && value !== false && value !== "";
}

function run(nodes: readonly Node[], scopes: unknown[], name: string): string {
  let out = "";
  for (const node of nodes) {
    if (node.kind === "text") out += node.text;
    else if (node.kind === "value") {
      const value = lookup(scopes, node.path, name);
      if (value === undefined || value === null || typeof value === "object") throw new TemplateError(`${name}: {{${node.path}}} has no value to print`);
      out += String(value);
    } else if (node.kind === "each") {
      const list = lookup(scopes, node.path, name, true);
      if (list === undefined || list === null) continue;
      if (!Array.isArray(list)) throw new TemplateError(`${name}: {{#each ${node.path}}} is not a list`);
      out += list.map((item, i) => run(node.body, [...scopes, { "@first": i === 0, "@last": i === list.length - 1, "@index": i }, item], name)).join(node.sep);
    } else out += run(truthy(lookup(scopes, node.path, name, true)) !== node.negate ? node.body : node.otherwise, scopes, name);
  }
  return out;
}

export function render(source: string, data: unknown, name = "template"): string {
  return run(parse(source, name), [data], name);
}
